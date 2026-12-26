// Evaluates TypeScript content sets, each in a Worker of its own, enforcing the purity and
// JSON-representability rules (DESIGN.md sections 1 and 3).
//
// Usage: node --disallow-code-generation-from-strings tools/content/evaluate.mjs <repository> [--timeout-ms <ms>]
//   [--view <name>] [--private-root <dir>]
// With a view, the statement `content/measured/<name>.ts` stands in for `content/local/view_distance.ts` where
// content/local imports it, so the sets that inherit the view take it; a set that imports the shipped statement
// itself keeps it. That is the measured tree's whole difference from the shipped one.
// With `--private-root <dir>`, entrypoints are evaluated under `<dir>/sets/` and private modules may import
// from `<dir>/{packs,sets,lib}` (and `<dir>/ui` for `.luau`) or fall back to `content/` at the same depth,
// refusing escapes, symlinks outside `<dir>` or its content folders, and imported shadowing of `content/`.
// Stdin: JSON array of `{ kind: 'file', path: string }` or `{ kind: 'given', name: string, source: string }`.
// Stdout: one JSON line per set, in order: `{"ok":true,"value":...}` or `{"ok":false,"error":"..."}`.

import fs from 'node:fs';
import module from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';

/** Minimum Node major version required for native TypeScript stripping and `module.registerHooks`. */
const REQUIRED_NODE_MAJOR = 26;

/** Per-Worker evaluation time limit, far above any real content set's evaluation time. */
const WORKER_TIMEOUT_MS = 10_000;

/** Subdirectories of a private game folder that may hold TypeScript or JSON content modules. */
const PRIVATE_CONTENT_SUBDIRS = ['packs', 'sets', 'lib'];

/**
 * @typedef {{ kind: 'file', path: string } | { kind: 'given', name: string, source: string }} SetRequest
 * @typedef {{ code: string } | { failure: string }} Stripped A module's JavaScript, or why it could
 *   not be read or its types not be stripped, which is the error of each set that imports it.
 * @typedef {{ repoRoot: string, privateRoot: string | null, request: SetRequest, modules: Map<string, Stripped>, given: Stripped | null, view: string | null }} WorkerInput
 *   `modules` holds every TypeScript module of `content/` (and, when `privateRoot` is set, of
 *   `<privateRoot>/{packs,sets,lib}`) by its absolute path, `given` the source of a given set,
 *   `view` the name of the measured statement that stands in for the shipped one.
 */

/**
 * Strips the types of one module. Stripping happens once here, in the main thread, rather than in
 * every Worker: Node's stripper (amaro) costs each isolate that uses it a start-up of its own,
 * which was most of what a Worker cost beyond its realm.
 * @param {string} source
 * @returns {Stripped}
 */
function strip(source) {
  try {
    return { code: module.stripTypeScriptTypes(source) };
  } catch (error) {
    return { failure: error instanceof Error ? (error.stack ?? error.message) : String(error) };
  }
}

/**
 * Strips every TypeScript module under `dir`, by absolute path, into `modules`.
 * @param {string} dir
 * @param {Map<string, Stripped>} modules
 */
function stripTree(dir, modules) {
  /** @type {fs.Dirent[]} */
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    // An unreadable folder holds no module an import can find, which fails that import alone.
    return;
  }
  for (const entry of entries) {
    const entryPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      stripTree(entryPath, modules);
    } else if (entry.name.endsWith('.ts')) {
      // A module that cannot be read fails the sets that import it, as one that cannot be
      // stripped does, and no others.
      /** @type {Stripped} */
      let stripped;
      try {
        stripped = strip(fs.readFileSync(entryPath, 'utf8'));
      } catch (error) {
        stripped = { failure: String(error) };
      }
      modules.set(entryPath, stripped);
    }
  }
}

/**
 * @param {unknown} error
 * @param {string | null} entryUrl
 * @param {string | null} virtualPath
 * @param {string | null} displayName
 * @returns {string}
 */
function formatError(error, entryUrl, virtualPath, displayName) {
  let text;
  if (error instanceof Error) {
    text = error.stack ?? `${error.name}: ${error.message}`;
  } else {
    text = String(error);
  }
  if (displayName !== null) {
    if (entryUrl !== null) {
      text = text.replaceAll(entryUrl, displayName);
    }
    if (virtualPath !== null) {
      text = text.replaceAll(virtualPath, displayName);
    }
    text = `${displayName}: ${text}`;
  }
  return text.toWellFormed();
}

/**
 * @param {string} childPath
 * @param {string} parentDir
 * @returns {boolean}
 */
function isInside(childPath, parentDir) {
  const rel = path.relative(parentDir, childPath);
  return rel !== '' && !rel.startsWith('..') && !path.isAbsolute(rel);
}

/**
 * @param {string} childPath
 * @param {readonly string[]} parentDirs
 * @returns {boolean}
 */
function isInsideAny(childPath, parentDirs) {
  return parentDirs.some((dir) => isInside(childPath, dir));
}

/**
 * Whether a directory entry exists at `filePath`, including a dangling symlink, so symlinks
 * cannot hide behind a fallback to `content/`.
 * @param {string} filePath
 * @returns {boolean}
 */
function entryExists(filePath) {
  try {
    fs.lstatSync(filePath);
    return true;
  } catch {
    return false;
  }
}

/**
 * Resolves symlinks on `filePath`, falling back to lexical resolution of a dangling symlink's
 * target so an escaping symlink is still refused at resolve time.
 * @param {string} filePath
 * @returns {string}
 */
function resolveTargetPath(filePath) {
  try {
    return fs.realpathSync(filePath);
  } catch {
    try {
      const stat = fs.lstatSync(filePath);
      if (stat.isSymbolicLink()) {
        return path.resolve(path.dirname(filePath), fs.readlinkSync(filePath));
      }
    } catch {
      // Missing path: validate lexically.
    }
    return filePath;
  }
}

/**
 * Denies clock, randomness, locale, environment, network and GC-dependent APIs in this Worker.
 */
function denyOutsideReads() {
  /**
   * @param {string} name
   * @param {string} reason
   */
  const denyGlobal = (name, reason) => {
    Object.defineProperty(globalThis, name, {
      get() {
        throw new Error(reason);
      },
      set() {
        throw new Error(reason);
      },
      configurable: false,
    });
  };

  denyGlobal('crypto', 'crypto is denied in content modules');
  denyGlobal('performance', 'performance is denied in content modules');
  denyGlobal('Intl', 'Intl is denied in content modules');
  denyGlobal('process', 'process is denied in content modules');
  denyGlobal('fetch', 'fetch is denied in content modules');
  denyGlobal('WeakRef', 'WeakRef is denied in content modules');
  denyGlobal('FinalizationRegistry', 'FinalizationRegistry is denied in content modules');

  Object.defineProperty(Math, 'random', {
    value() {
      throw new Error('Math.random is denied in content modules');
    },
    writable: false,
    configurable: false,
  });

  const RealDate = Date;
  const denyNow = () => {
    throw new Error('Date.now is denied in content modules');
  };
  Object.defineProperty(RealDate, 'now', {
    value: denyNow,
    writable: false,
    configurable: false,
  });

  /**
   * @param {...unknown} args
   * @returns {Date}
   */
  function DeniedDate(...args) {
    if (!new.target) {
      throw new Error('Date() is denied in content modules');
    }
    if (args.length === 0) {
      throw new Error('new Date() without arguments is denied in content modules');
    }
    return Reflect.construct(RealDate, args, new.target);
  }
  DeniedDate.prototype = RealDate.prototype;
  Object.setPrototypeOf(DeniedDate, RealDate);
  Object.defineProperty(RealDate.prototype, 'constructor', {
    value: DeniedDate,
    writable: false,
    configurable: false,
  });
  Object.defineProperty(DeniedDate, 'now', {
    value: denyNow,
    writable: false,
    configurable: false,
  });
  Object.defineProperty(globalThis, 'Date', {
    value: DeniedDate,
    writable: false,
    configurable: false,
  });

  /** @param {string} name */
  const denyLocale = (name) => () => {
    throw new Error(`${name} is denied in content modules`);
  };
  /** @type {object} */
  const typedArrayProto = Object.getPrototypeOf(Uint8Array.prototype);
  /** @type {Array<[object, string]>} */
  const localeMethods = [
    [Object.prototype, 'toLocaleString'],
    [Number.prototype, 'toLocaleString'],
    [BigInt.prototype, 'toLocaleString'],
    [Array.prototype, 'toLocaleString'],
    [RealDate.prototype, 'toLocaleString'],
    [RealDate.prototype, 'toLocaleDateString'],
    [RealDate.prototype, 'toLocaleTimeString'],
    [String.prototype, 'localeCompare'],
    [String.prototype, 'toLocaleLowerCase'],
    [String.prototype, 'toLocaleUpperCase'],
    [typedArrayProto, 'toLocaleString'],
  ];
  for (const [proto, method] of localeMethods) {
    Object.defineProperty(proto, method, {
      value: denyLocale(method),
      writable: false,
      configurable: false,
    });
  }
}

/**
 * Walks `value` once, refusing anything that cannot be represented faithfully in JSON (including
 * accessors, non-enumerable properties, extra array properties and lone UTF-16 surrogates), and
 * returns a fresh plain JSON snapshot so serialization reads only what was validated.
 * @param {unknown} value
 * @param {string} at
 * @param {Set<object>} active
 * @returns {unknown}
 */
function snapshotValue(value, at, active) {
  const where = at === '' ? '<root>' : at;
  if (value === undefined) {
    throw new Error(`undefined is not representable in JSON at ${where}`);
  }
  if (value === null || typeof value === 'boolean') {
    return value;
  }
  if (typeof value === 'string') {
    if (!value.isWellFormed()) {
      throw new Error(`ill-formed Unicode string is not representable in JSON at ${where}`);
    }
    return value;
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) {
      throw new Error(`non-finite number (${value}) is not representable in JSON at ${where}`);
    }
    if (Object.is(value, -0)) {
      throw new Error(`-0 is not representable in JSON at ${where}`);
    }
    if (Number.isInteger(value) && !Number.isSafeInteger(value)) {
      throw new Error(`integer ${value} exceeds Number.MAX_SAFE_INTEGER at ${where}`);
    }
    return value;
  }
  if (typeof value === 'function' || typeof value === 'symbol' || typeof value === 'bigint') {
    throw new Error(`${typeof value} is not representable in JSON at ${where}`);
  }
  if (typeof value !== 'object') {
    throw new Error(`unsupported value of type ${typeof value} at ${where}`);
  }

  if (active.has(value)) {
    throw new Error(`circular reference at ${where}`);
  }

  if (Array.isArray(value)) {
    if (Object.getPrototypeOf(value) !== Array.prototype) {
      const tag = value.constructor && value.constructor.name ? value.constructor.name : 'non-plain array';
      throw new Error(`non-plain object (${tag}) is not representable in JSON at ${where}`);
    }
    if (Object.getOwnPropertySymbols(value).length > 0) {
      throw new Error(`symbol key is not representable in JSON at ${where}`);
    }
    for (const key of Object.getOwnPropertyNames(value)) {
      if (key === 'length') {
        continue;
      }
      const idx = Number(key);
      if (!Number.isInteger(idx) || idx < 0 || idx >= value.length || String(idx) !== key) {
        throw new Error(`extra array property (${key.toWellFormed()}) is not representable in JSON at ${where}`);
      }
    }
    active.add(value);
    /** @type {unknown[]} */
    const out = new Array(value.length);
    for (let i = 0; i < value.length; i += 1) {
      const desc = Object.getOwnPropertyDescriptor(value, i);
      if (desc === undefined) {
        throw new Error(`array hole is not representable in JSON at ${where}[${i}]`);
      }
      if (!('value' in desc)) {
        throw new Error(`accessor property is not representable in JSON at ${where}[${i}]`);
      }
      if (!desc.enumerable) {
        throw new Error(`non-enumerable property is not representable in JSON at ${where}[${i}]`);
      }
      out[i] = snapshotValue(desc.value, `${at}[${i}]`, active);
    }
    active.delete(value);
    return out;
  }

  const proto = Object.getPrototypeOf(value);
  if (proto !== Object.prototype && proto !== null) {
    const tag = value.constructor && value.constructor.name ? value.constructor.name : 'non-plain object';
    throw new Error(`non-plain object (${tag}) is not representable in JSON at ${where}`);
  }
  if (Object.getOwnPropertySymbols(value).length > 0) {
    throw new Error(`symbol key is not representable in JSON at ${where}`);
  }

  active.add(value);
  /** @type {Record<string, unknown>} */
  const out = Object.create(null);
  for (const key of Object.getOwnPropertyNames(value)) {
    if (!key.isWellFormed()) {
      throw new Error(`ill-formed Unicode key is not representable in JSON at ${at}/${key.toWellFormed()}`);
    }
    const desc = Object.getOwnPropertyDescriptor(value, key);
    if (desc === undefined) {
      continue;
    }
    if (!('value' in desc)) {
      throw new Error(`accessor property is not representable in JSON at ${at}/${key}`);
    }
    if (!desc.enumerable) {
      throw new Error(`non-enumerable property is not representable in JSON at ${at}/${key}`);
    }
    out[key] = snapshotValue(desc.value, `${at}/${key}`, active);
  }
  active.delete(value);
  return out;
}

/**
 * The loaded module for a TypeScript module's stripped form, which fails as the module's import
 * does when it could not be read or its types not be stripped, or when it is not one of content's:
 * a `.ts` module is never left to Node's own loader.
 * @param {Stripped | null | undefined} stripped
 * @param {string} url
 * @returns {{ format: 'module', source: string, shortCircuit: true }}
 */
function moduleOf(stripped, url) {
  if (stripped === null || stripped === undefined) {
    throw new Error(`Cannot find module '${url}'`);
  }
  if ('failure' in stripped) {
    const error = new Error(`${url} cannot be loaded`);
    error.stack = `${error.message}:\n${stripped.failure}`;
    throw error;
  }
  return { format: 'module', source: stripped.code, shortCircuit: true };
}

async function runWorker() {
  if (parentPort === null) {
    throw new Error('worker started without parentPort');
  }
  const port = parentPort;
  const { repoRoot, privateRoot, request, modules, given, view } = /** @type {WorkerInput} */ (workerData);
  const realRepo = fs.realpathSync(repoRoot);
  const contentDir = path.join(realRepo, 'content');
  const localDir = path.join(contentDir, 'local');
  const shippedView = path.join(localDir, 'view_distance.ts');
  const measuredView = view === null ? null : path.join(contentDir, 'measured', `${view}.ts`);
  const assetsDir = path.join(realRepo, 'assets');
  const uiDir = path.join(contentDir, 'ui');
  const privateTsDirs =
    privateRoot === null ? [] : PRIVATE_CONTENT_SUBDIRS.map((sub) => path.join(privateRoot, sub));
  const privateSetsDir = privateRoot === null ? null : path.join(privateRoot, 'sets');
  const privateUiDir = privateRoot === null ? null : path.join(privateRoot, 'ui');
  const selfUrl = import.meta.url;

  /** @type {string} */
  let entryUrl;
  /** @type {string | null} */
  let virtualPath = null;
  /** @type {string} */
  let displayName;
  /** @type {string | null} */
  let entryFilePath = null;

  if (request.kind === 'file') {
    const baseRoot = privateRoot ?? realRepo;
    const absPath = path.resolve(baseRoot, request.path);
    entryFilePath = absPath;
    entryUrl = pathToFileURL(absPath).href;
    displayName = request.path;
  } else if (privateSetsDir !== null) {
    virtualPath = path.join(privateSetsDir, `${request.name}.content.ts`);
    const url = pathToFileURL(virtualPath);
    url.searchParams.set('given', '1');
    entryUrl = url.href;
    displayName = `sets/${request.name}.content.ts (given)`;
  } else {
    virtualPath = path.join(contentDir, 'sets', `${request.name}.content.ts`);
    const url = pathToFileURL(virtualPath);
    url.searchParams.set('given', '1');
    entryUrl = url.href;
    displayName = `content/sets/${request.name}.content.ts (given)`;
  }

  try {
    if (privateRoot !== null && privateSetsDir !== null && entryFilePath !== null) {
      const realEntry = resolveTargetPath(entryFilePath);
      if (!isInside(entryFilePath, privateSetsDir) || !isInside(realEntry, privateSetsDir)) {
        throw new Error(`entry refused (outside private sets/): ${request.kind === 'file' ? request.path : displayName}`);
      }
    }

    module.registerHooks({
      resolve(specifier, context, _nextResolve) {
        if (context.parentURL === selfUrl && specifier === entryUrl) {
          return { url: specifier, shortCircuit: true };
        }
        if (!specifier.startsWith('./') && !specifier.startsWith('../')) {
          throw new Error(`import refused (must be relative): ${specifier}`);
        }
        const resolvedUrl = new URL(specifier, context.parentURL);
        if (resolvedUrl.protocol !== 'file:' || resolvedUrl.search !== '' || resolvedUrl.hash !== '') {
          throw new Error(`import refused: ${specifier}`);
        }
        const filePath = path.resolve(fileURLToPath(resolvedUrl));
        const parentPath =
          context.parentURL !== undefined ? path.resolve(fileURLToPath(context.parentURL)) : null;
        const fromPrivate = privateRoot !== null && parentPath !== null && isInside(parentPath, privateRoot);

        if (fromPrivate && privateRoot !== null && privateUiDir !== null) {
          if (!isInside(filePath, privateRoot)) {
            throw new Error(`import refused (escapes private root): ${specifier}`);
          }
          const rel = path.relative(privateRoot, filePath);
          const relPosix = rel.split(path.sep).join('/');
          const publicPath = path.join(contentDir, rel);
          const privateExists = entryExists(filePath);
          const publicExists = entryExists(publicPath);

          if (filePath.endsWith('.ts')) {
            if (privateExists) {
              if (!isInsideAny(filePath, privateTsDirs)) {
                throw new Error(`import refused (.ts in private root outside packs/, sets/, lib/): ${specifier}`);
              }
              const realTarget = resolveTargetPath(filePath);
              if (!isInside(realTarget, privateRoot)) {
                throw new Error(`import refused (escapes private root): ${specifier}`);
              }
              if (!isInsideAny(realTarget, privateTsDirs)) {
                throw new Error(`import refused (.ts in private root outside packs/, sets/, lib/): ${specifier}`);
              }
              if (publicExists) {
                throw new Error(`import refused (shadows public module content/${relPosix}): ${specifier}`);
              }
              return { url: pathToFileURL(filePath).href, shortCircuit: true };
            }
            if (publicExists) {
              const checkPath = resolveTargetPath(publicPath);
              if (!isInside(publicPath, contentDir) || !isInside(checkPath, contentDir)) {
                throw new Error(`import refused (.ts outside content/): ${specifier}`);
              }
              return { url: pathToFileURL(publicPath).href, shortCircuit: true };
            }
            if (!isInsideAny(filePath, privateTsDirs)) {
              throw new Error(`import refused (.ts in private root outside packs/, sets/, lib/): ${specifier}`);
            }
            return { url: pathToFileURL(filePath).href, shortCircuit: true };
          }
          if (filePath.endsWith('.json')) {
            if (privateExists) {
              if (!isInsideAny(filePath, privateTsDirs)) {
                throw new Error(`import refused (.json in private root outside packs/, sets/, lib/): ${specifier}`);
              }
              const realTarget = resolveTargetPath(filePath);
              if (!isInside(realTarget, privateRoot)) {
                throw new Error(`import refused (escapes private root): ${specifier}`);
              }
              if (!isInsideAny(realTarget, privateTsDirs)) {
                throw new Error(`import refused (.json in private root outside packs/, sets/, lib/): ${specifier}`);
              }
              if (publicExists) {
                throw new Error(`import refused (shadows public module content/${relPosix}): ${specifier}`);
              }
              return { url: pathToFileURL(filePath).href, shortCircuit: true };
            }
            if (publicExists) {
              const checkPath = resolveTargetPath(publicPath);
              if (!isInside(publicPath, contentDir) || !isInside(checkPath, contentDir)) {
                throw new Error(`import refused (.json outside content/ and assets/): ${specifier}`);
              }
              return { url: pathToFileURL(publicPath).href, shortCircuit: true };
            }
            if (!isInsideAny(filePath, privateTsDirs)) {
              throw new Error(`import refused (.json in private root outside packs/, sets/, lib/): ${specifier}`);
            }
            return { url: pathToFileURL(filePath).href, shortCircuit: true };
          }
          if (filePath.endsWith('.luau')) {
            if (privateExists) {
              if (!isInside(filePath, privateUiDir)) {
                throw new Error(`import refused (.luau in private root outside ui/): ${specifier}`);
              }
              const realTarget = resolveTargetPath(filePath);
              if (!isInside(realTarget, privateRoot)) {
                throw new Error(`import refused (escapes private root): ${specifier}`);
              }
              if (!isInside(realTarget, privateUiDir)) {
                throw new Error(`import refused (.luau in private root outside ui/): ${specifier}`);
              }
              if (publicExists) {
                throw new Error(`import refused (shadows public module content/${relPosix}): ${specifier}`);
              }
              return { url: pathToFileURL(filePath).href, shortCircuit: true };
            }
            if (publicExists) {
              const checkPath = resolveTargetPath(publicPath);
              if (!isInside(publicPath, uiDir) || !isInside(checkPath, uiDir)) {
                throw new Error(`import refused (.luau outside content/ui/): ${specifier}`);
              }
              return { url: pathToFileURL(publicPath).href, shortCircuit: true };
            }
            if (!isInside(filePath, privateUiDir)) {
              throw new Error(`import refused (.luau in private root outside ui/): ${specifier}`);
            }
            return { url: pathToFileURL(filePath).href, shortCircuit: true };
          }
          throw new Error(`import refused (disallowed file type): ${specifier}`);
        }

        // Only content/local's own import of the statement is replaced, so that a set stating the shipped view
        // by a direct import of it (trial-view-shipped) keeps the shipped one under a measured tree.
        if (
          measuredView !== null &&
          filePath === shippedView &&
          parentPath !== null &&
          path.dirname(parentPath) === localDir
        ) {
          return { url: pathToFileURL(measuredView).href, shortCircuit: true };
        }
        const checkPath = resolveTargetPath(filePath);
        if (filePath.endsWith('.ts')) {
          if (!isInside(filePath, contentDir) || !isInside(checkPath, contentDir)) {
            throw new Error(`import refused (.ts outside content/): ${specifier}`);
          }
          return { url: resolvedUrl.href, shortCircuit: true };
        }
        if (filePath.endsWith('.json')) {
          const allowedLexical = isInside(filePath, contentDir) || isInside(filePath, assetsDir);
          const allowedReal = isInside(checkPath, contentDir) || isInside(checkPath, assetsDir);
          if (!allowedLexical || !allowedReal) {
            throw new Error(`import refused (.json outside content/ and assets/): ${specifier}`);
          }
          return { url: resolvedUrl.href, shortCircuit: true };
        }
        if (filePath.endsWith('.luau')) {
          if (!isInside(filePath, uiDir) || !isInside(checkPath, uiDir)) {
            throw new Error(`import refused (.luau outside content/ui/): ${specifier}`);
          }
          return { url: resolvedUrl.href, shortCircuit: true };
        }
        throw new Error(`import refused (disallowed file type): ${specifier}`);
      },
      load(url, context, nextLoad) {
        if (request.kind === 'given' && url === entryUrl) {
          return moduleOf(given, url);
        }
        // Classified by the decoded, normalized path, as `resolve` does, so that a `.ts` module the
        // table lacks is refused and never handed to Node's own loader.
        const filePath = url.startsWith('file:') ? path.resolve(fileURLToPath(url)) : null;
        if (filePath !== null && filePath.endsWith('.ts')) {
          return moduleOf(modules.get(filePath), url);
        }
        if (filePath !== null && filePath.endsWith('.luau')) {
          // The one source read verbatim into the output: its line endings are the compile's, not the
          // checkout's, so the bytes are the same on every platform (DESIGN.md section 5).
          const text = fs.readFileSync(filePath, 'utf8').replaceAll('\r\n', '\n');
          return {
            format: 'module',
            source: `export default ${JSON.stringify(text)};\n`,
            shortCircuit: true,
          };
        }
        return nextLoad(url, context);
      },
    });

    denyOutsideReads();

    /** @type {Record<string, unknown>} */
    const mod = await import(entryUrl);
    if (!Object.prototype.hasOwnProperty.call(mod, 'default')) {
      throw new Error('content set has no default export');
    }
    const doc = mod['default'];
    if (typeof doc === 'function') {
      throw new Error('default export must not be a function');
    }
    const snapshot = snapshotValue(doc, '', new Set());
    port.postMessage(JSON.stringify({ ok: true, value: snapshot }));
  } catch (error) {
    port.postMessage(
      JSON.stringify({
        ok: false,
        error: formatError(error, entryUrl, virtualPath, displayName),
      }),
    );
  }
}

/**
 * @param {string} repoRoot
 * @param {string | null} privateRoot
 * @param {SetRequest} request
 * @param {Map<string, Stripped>} modules
 * @param {number} timeoutMs
 * @param {string | null} view
 * @returns {Promise<string>}
 */
function evaluateInWorker(repoRoot, privateRoot, request, modules, timeoutMs, view) {
  return new Promise((resolve) => {
    const displayName =
      request.kind === 'file'
        ? request.path
        : privateRoot !== null
          ? `sets/${request.name}.content.ts (given)`
          : `content/sets/${request.name}.content.ts (given)`;
    const worker = new Worker(new URL(import.meta.url), {
      workerData: /** @type {WorkerInput} */ ({
        repoRoot,
        privateRoot,
        request,
        modules,
        given: request.kind === 'given' ? strip(request.source) : null,
        view,
      }),
      stdout: true,
      stderr: true,
      env: { ...process.env, TZ: 'UTC' },
    });

    worker.stdout.on('data', (chunk) => {
      process.stderr.write(chunk);
    });
    worker.stderr.on('data', (chunk) => {
      process.stderr.write(chunk);
    });

    let settled = false;
    /** @param {string} line */
    const finish = (line) => {
      if (settled) {
        return;
      }
      settled = true;
      clearTimeout(timer);
      void worker.terminate().finally(() => {
        resolve(line);
      });
    };

    const timer = setTimeout(() => {
      finish(
        JSON.stringify({
          ok: false,
          error: `${displayName}: evaluation timed out after ${timeoutMs} ms`,
        }),
      );
    }, timeoutMs);

    worker.on('message', (line) => {
      finish(String(line));
    });
    worker.on('error', (error) => {
      finish(
        JSON.stringify({
          ok: false,
          error: formatError(error, null, null, displayName),
        }),
      );
    });
    worker.on('exit', (code) => {
      finish(
        JSON.stringify({
          ok: false,
          error:
            code === 0
              ? `${displayName}: worker exited without producing a result`
              : `${displayName}: worker exited with code ${code}`,
        }),
      );
    });
  });
}

/**
 * @returns {Promise<string>}
 */
function readStdin() {
  return new Promise((resolve, reject) => {
    /** @type {Buffer[]} */
    const chunks = [];
    process.stdin.on('data', (chunk) => {
      chunks.push(typeof chunk === 'string' ? Buffer.from(chunk) : chunk);
    });
    process.stdin.on('end', () => {
      resolve(Buffer.concat(chunks).toString('utf8'));
    });
    process.stdin.on('error', reject);
  });
}

async function runMain() {
  const major = Number(process.versions.node.split('.')[0]);
  if (!Number.isInteger(major) || major < REQUIRED_NODE_MAJOR) {
    process.stderr.write(
      `evaluate.mjs: Node ${REQUIRED_NODE_MAJOR}+ is required (found ${process.versions.node})\n`,
    );
    process.exitCode = 1;
    return;
  }

  const args = process.argv.slice(2);
  const repoArg = args[0];
  if (repoArg === undefined || repoArg.startsWith('-')) {
    process.stderr.write(
      'usage: evaluate.mjs <repository> [--timeout-ms <ms>] [--view <name>] [--private-root <dir>]\n',
    );
    process.exitCode = 2;
    return;
  }

  let timeoutMs = WORKER_TIMEOUT_MS;
  /** @type {string | null} */
  let view = null;
  /** @type {string | null} */
  let privateRootArg = null;
  for (let i = 1; i < args.length; i += 2) {
    if (args[i] === '--view' && args[i + 1] !== undefined) {
      view = String(args[i + 1]);
    } else if (args[i] === '--private-root' && args[i + 1] !== undefined) {
      privateRootArg = String(args[i + 1]);
    } else if (args[i] === '--timeout-ms' && args[i + 1] !== undefined) {
      const parsed = Number(args[i + 1]);
      if (!Number.isFinite(parsed) || parsed <= 0) {
        process.stderr.write(`evaluate.mjs: invalid --timeout-ms: ${args[i + 1]}\n`);
        process.exitCode = 2;
        return;
      }
      timeoutMs = parsed;
    } else {
      process.stderr.write(`evaluate.mjs: unexpected argument: ${args[i]}\n`);
      process.exitCode = 2;
      return;
    }
  }

  const repoRoot = path.resolve(repoArg);
  /** @type {string | null} */
  let privateRoot = null;
  if (privateRootArg !== null) {
    try {
      const resolved = fs.realpathSync(path.resolve(privateRootArg));
      if (!fs.statSync(resolved).isDirectory()) {
        process.stderr.write(`evaluate.mjs: --private-root is not a directory: ${privateRootArg}\n`);
        process.exitCode = 1;
        return;
      }
      privateRoot = resolved;
    } catch (error) {
      process.stderr.write(`evaluate.mjs: invalid --private-root (${privateRootArg}): ${String(error)}\n`);
      process.exitCode = 1;
      return;
    }
  }

  const raw = await readStdin();
  /** @type {unknown} */
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    process.stderr.write(`evaluate.mjs: invalid JSON on stdin: ${String(error)}\n`);
    process.exitCode = 1;
    return;
  }
  if (!Array.isArray(parsed)) {
    process.stderr.write('evaluate.mjs: stdin must be a JSON array of set requests\n');
    process.exitCode = 1;
    return;
  }

  const requests = /** @type {SetRequest[]} */ (parsed);
  /** @type {Map<string, Stripped>} */
  const modules = new Map();
  stripTree(path.join(fs.realpathSync(repoRoot), 'content'), modules);
  if (privateRoot !== null) {
    // Only content subfolders are stripped so design notes and throw-away TS programs beside them stay unread.
    for (const sub of PRIVATE_CONTENT_SUBDIRS) {
      const subDir = path.join(privateRoot, sub);
      try {
        if (fs.lstatSync(subDir).isDirectory()) {
          stripTree(subDir, modules);
        }
      } catch {
        // An absent content subfolder holds no modules; any import into it fails on its own.
      }
    }
  }
  const lines = await Promise.all(
    requests.map((request) => evaluateInWorker(repoRoot, privateRoot, request, modules, timeoutMs, view)),
  );

  const output = lines.length === 0 ? '' : `${lines.join('\n')}\n`;
  await new Promise((resolve, reject) => {
    process.stdout.write(output, (error) => {
      if (error) {
        reject(error);
      } else {
        resolve(undefined);
      }
    });
  });
}

if (isMainThread) {
  runMain().catch((error) => {
    process.stderr.write(`evaluate.mjs: ${formatError(error, null, null, null)}\n`);
    process.exitCode = 1;
  });
} else {
  void runWorker();
}
