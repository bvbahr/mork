// Pure binary glTF 2.0 (GLB) reader and canonical writer for mork's standalone figure subset
// (core/src/actors/figure.rs). Uses only ES2024 typed arrays and DataView so art/ stays free of host
// runtime globals and produces identical bytes across platforms.

import { canonF32, canonNum, quatToMat } from './math.ts';
import type { Quat, Vec3, Vec4 } from './math.ts';

export const GLTF_FLOAT = 5126;
export const GLTF_UNSIGNED_BYTE = 5121;
export const GLTF_UNSIGNED_SHORT = 5123;
export const GLTF_UNSIGNED_INT = 5125;

export interface GltfNodeJson {
  readonly name?: string;
  readonly children?: readonly number[];
  readonly mesh?: number;
  readonly skin?: number;
  readonly translation?: readonly number[];
  readonly rotation?: readonly number[];
  readonly scale?: readonly number[];
  readonly matrix?: readonly number[];
}

export interface GltfAccessorJson {
  readonly bufferView: number;
  readonly byteOffset?: number;
  readonly componentType: number;
  readonly count: number;
  readonly type: string;
  readonly min?: readonly number[];
  readonly max?: readonly number[];
}

export interface GltfBufferViewJson {
  readonly buffer: number;
  readonly byteOffset?: number;
  readonly byteLength: number;
  readonly byteStride?: number;
}

export interface GltfAnimationJson {
  readonly name?: string;
  readonly channels: readonly {
    readonly sampler: number;
    readonly target: { readonly node?: number; readonly path: string };
  }[];
  readonly samplers: readonly {
    readonly input: number;
    readonly output: number;
    readonly interpolation?: string;
  }[];
}

export interface GltfSkinJson {
  readonly joints: readonly number[];
  readonly skeleton?: number;
  readonly inverseBindMatrices?: number;
}

export interface GltfMeshJson {
  readonly name?: string;
  readonly primitives: readonly {
    readonly attributes: Readonly<Record<string, number>>;
    readonly indices?: number;
    readonly mode?: number;
  }[];
}

export interface GltfSceneJson {
  readonly nodes?: readonly number[];
  readonly extras?: Readonly<Record<string, unknown>>;
}

export interface GltfJson {
  readonly asset: { readonly version: string; readonly generator?: string };
  readonly scene?: number;
  readonly scenes?: readonly GltfSceneJson[];
  readonly buffers?: readonly { readonly byteLength: number; readonly uri?: string }[];
  readonly bufferViews: readonly GltfBufferViewJson[];
  readonly accessors: readonly GltfAccessorJson[];
  readonly nodes: readonly GltfNodeJson[];
  readonly skins?: readonly GltfSkinJson[];
  readonly meshes?: readonly GltfMeshJson[];
  readonly animations?: readonly GltfAnimationJson[];
}

export interface GlbChannel {
  readonly node: number;
  readonly path: string;
  readonly interp: string;
  readonly times: () => number[];
  readonly values: () => number[][];
}

export interface ParsedGlb {
  readonly json: GltfJson;
  readonly bin: Uint8Array;
  readonly nodes: readonly GltfNodeJson[];
  readonly parent: ReadonlyMap<number, number>;
  readonly clips: ReadonlyMap<string, readonly GlbChannel[]>;
  readonly accessorScalars: (index: number) => number[];
  readonly accessorVectors: (index: number) => number[][];
}

const TYPE_WIDTH: Readonly<Record<string, number>> = {
  SCALAR: 1,
  VEC2: 2,
  VEC3: 3,
  VEC4: 4,
  MAT4: 16,
};

function decodeUtf8(bytes: Uint8Array): string {
  const out: string[] = [];
  let i = 0;
  while (i < bytes.length) {
    const b0 = bytes[i++]!;
    if (b0 < 0x80) {
      out.push(String.fromCharCode(b0));
    } else if ((b0 & 0xe0) === 0xc0) {
      const b1 = bytes[i++]!;
      out.push(String.fromCharCode(((b0 & 0x1f) << 6) | (b1 & 0x3f)));
    } else if ((b0 & 0xf0) === 0xe0) {
      const b1 = bytes[i++]!;
      const b2 = bytes[i++]!;
      out.push(String.fromCharCode(((b0 & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f)));
    } else {
      const b1 = bytes[i++]!;
      const b2 = bytes[i++]!;
      const b3 = bytes[i++]!;
      const cp = ((b0 & 0x07) << 18) | ((b1 & 0x3f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f);
      out.push(String.fromCodePoint(cp));
    }
  }
  return out.join('');
}

export function encodeUtf8(text: string): Uint8Array {
  const out: number[] = [];
  for (let i = 0; i < text.length; i++) {
    let cp = text.charCodeAt(i);
    if (cp >= 0xd800 && cp <= 0xdbff && i + 1 < text.length) {
      const lo = text.charCodeAt(++i);
      cp = 0x10000 + ((cp - 0xd800) << 10) + (lo - 0xdc00);
    }
    if (cp < 0x80) {
      out.push(cp);
    } else if (cp < 0x800) {
      out.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
    } else if (cp < 0x10000) {
      out.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
    } else {
      out.push(
        0xf0 | (cp >> 18),
        0x80 | ((cp >> 12) & 0x3f),
        0x80 | ((cp >> 6) & 0x3f),
        0x80 | (cp & 0x3f),
      );
    }
  }
  return new Uint8Array(out);
}

function canonicalValue(value: unknown): unknown {
  if (typeof value === 'number') return canonNum(value);
  if (Array.isArray(value)) return value.map(canonicalValue);
  if (value !== null && typeof value === 'object') {
    const rec = value as Record<string, unknown>;
    const sorted: Record<string, unknown> = {};
    for (const key of Object.keys(rec).sort()) {
      const v = rec[key];
      if (v !== undefined) sorted[key] = canonicalValue(v);
    }
    return sorted;
  }
  return value;
}

export function canonicalJson(value: unknown): string {
  return JSON.stringify(canonicalValue(value));
}

export function readGlb(bytes: Uint8Array): ParsedGlb {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.byteLength < 20 || view.getUint32(0, true) !== 0x46546c67 || view.getUint32(4, true) !== 2) {
    throw new Error('not a binary glTF 2.0 (GLB) file');
  }
  const jsonLen = view.getUint32(12, true);
  if (view.getUint32(16, true) !== 0x4e4f534a) throw new Error('first GLB chunk is not JSON');
  const jsonBytes = bytes.subarray(20, 20 + jsonLen);
  const json = JSON.parse(decodeUtf8(jsonBytes)) as GltfJson;
  const binOff = 20 + jsonLen;
  let bin: Uint8Array = new Uint8Array(0);
  if (binOff + 8 <= bytes.byteLength && view.getUint32(binOff + 4, true) === 0x004e4942) {
    const binLen = view.getUint32(binOff, true);
    bin = bytes.subarray(binOff + 8, binOff + 8 + binLen);
  }
  const binView = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);

  const readComponent = (componentType: number, byteAt: number): number => {
    switch (componentType) {
      case GLTF_FLOAT:
        return binView.getFloat32(byteAt, true);
      case GLTF_UNSIGNED_BYTE:
        return binView.getUint8(byteAt);
      case GLTF_UNSIGNED_SHORT:
        return binView.getUint16(byteAt, true);
      case GLTF_UNSIGNED_INT:
        return binView.getUint32(byteAt, true);
      default:
        throw new Error(`unsupported componentType ${componentType}`);
    }
  };

  const componentBytes = (componentType: number): number => {
    switch (componentType) {
      case GLTF_FLOAT:
      case GLTF_UNSIGNED_INT:
        return 4;
      case GLTF_UNSIGNED_SHORT:
        return 2;
      case GLTF_UNSIGNED_BYTE:
        return 1;
      default:
        throw new Error(`unsupported componentType ${componentType}`);
    }
  };

  const readRaw = (index: number): { width: number; values: number[] } => {
    const acc = json.accessors[index];
    if (!acc) throw new Error(`missing accessor ${index}`);
    const bv = json.bufferViews[acc.bufferView];
    if (!bv) throw new Error(`missing bufferView ${acc.bufferView}`);
    const width = TYPE_WIDTH[acc.type];
    if (width === undefined) throw new Error(`unsupported accessor type ${acc.type}`);
    const elemSize = componentBytes(acc.componentType);
    const start = (bv.byteOffset ?? 0) + (acc.byteOffset ?? 0);
    const stride = bv.byteStride ?? elemSize * width;
    const out: number[] = [];
    for (let n = 0; n < acc.count; n++) {
      const base = start + n * stride;
      for (let c = 0; c < width; c++) {
        out.push(readComponent(acc.componentType, base + c * elemSize));
      }
    }
    return { width, values: out };
  };

  const accessorScalars = (index: number): number[] => {
    const { width, values } = readRaw(index);
    if (width !== 1) throw new Error(`accessor ${index} is not SCALAR`);
    return values;
  };

  const accessorVectors = (index: number): number[][] => {
    const { width, values } = readRaw(index);
    const out: number[][] = [];
    for (let i = 0; i < values.length; i += width) {
      out.push(values.slice(i, i + width));
    }
    return out;
  };

  const parent = new Map<number, number>();
  json.nodes.forEach((node, i) => {
    for (const child of node.children ?? []) parent.set(child, i);
  });

  const clips = new Map<string, GlbChannel[]>();
  for (const anim of json.animations ?? []) {
    if (!anim.name) continue;
    const channels: GlbChannel[] = [];
    for (const ch of anim.channels) {
      if (ch.target.node === undefined) continue;
      const sampler = anim.samplers[ch.sampler];
      if (!sampler) throw new Error(`missing sampler ${ch.sampler} in clip ${anim.name}`);
      channels.push({
        node: ch.target.node,
        path: ch.target.path,
        interp: sampler.interpolation ?? 'LINEAR',
        times: () => accessorScalars(sampler.input),
        values: () => accessorVectors(sampler.output),
      });
    }
    clips.set(anim.name, channels);
  }

  return { json, bin, nodes: json.nodes, parent, clips, accessorScalars, accessorVectors };
}

export interface FigureClipInput {
  readonly name: string;
  readonly times: readonly number[];
  readonly rootTranslations?: readonly Vec3[];
  readonly boneRotations: ReadonlyMap<number, readonly Quat[]>;
}

export interface FigureLowerBodySpineShare {
  readonly bone: string;
  readonly share: number;
}

export interface FigureLowerBody {
  readonly yawLimitDeg: number;
  readonly spine: readonly FigureLowerBodySpineShare[];
}

export interface FigureExtrasMork {
  readonly headBone: string;
  readonly lookAt: { readonly yawLimitDeg: number; readonly turnRateDegPerSecond: number };
  readonly groundBones: readonly string[];
  readonly strideMetres: number;
  readonly idleBlendSpeed: number;
  readonly hitAtSimSeconds: number;
  readonly attackReleaseSeconds: number;
  readonly attackFreedBones: readonly string[];
  readonly flinchReleaseSeconds: number;
  readonly flinchFreedBones: readonly string[];
  readonly lowerBody?: FigureLowerBody;
  readonly clips: {
    readonly idle: { readonly spanSeconds: number };
    readonly walk: { readonly spanSeconds: number; readonly cycles: number };
  };
}

export interface FigureGlbInput {
  readonly name: string;
  readonly bones: readonly string[];
  readonly parents: readonly number[];
  readonly restLocalTranslation: readonly Vec3[];
  readonly restLocalRotation: readonly Quat[];
  readonly restWorldRotation: readonly Quat[];
  readonly restWorldPosition: readonly Vec3[];
  readonly positions: readonly Vec3[];
  readonly normals: readonly Vec3[];
  readonly colors: readonly Vec4[];
  readonly joints: readonly number[];
  readonly indices: readonly number[];
  readonly clips: readonly FigureClipInput[];
  readonly extras: FigureExtrasMork;
}

class BinBuilder {
  private readonly chunks: Uint8Array[] = [];
  readonly bufferViews: GltfBufferViewJson[] = [];
  readonly accessors: GltfAccessorJson[] = [];
  private offset = 0;

  private align4(): void {
    const pad = (4 - (this.offset % 4)) % 4;
    if (pad > 0) {
      this.chunks.push(new Uint8Array(pad));
      this.offset += pad;
    }
  }

  private pushView(bytes: Uint8Array): number {
    this.align4();
    const viewIndex = this.bufferViews.length;
    this.bufferViews.push({ buffer: 0, byteOffset: this.offset, byteLength: bytes.byteLength });
    this.chunks.push(bytes);
    this.offset += bytes.byteLength;
    return viewIndex;
  }

  addFloatVectors(
    vectors: readonly (readonly number[])[],
    type: 'VEC3' | 'VEC4' | 'MAT4',
    width: number,
    withBounds: boolean,
  ): number {
    const buf = new ArrayBuffer(vectors.length * width * 4);
    const dv = new DataView(buf);
    const min = new Array<number>(width).fill(Infinity);
    const max = new Array<number>(width).fill(-Infinity);
    for (let i = 0; i < vectors.length; i++) {
      const vec = vectors[i]!;
      for (let c = 0; c < width; c++) {
        const val = canonF32(vec[c]!);
        dv.setFloat32((i * width + c) * 4, val, true);
        if (val < min[c]!) min[c] = val;
        if (val > max[c]!) max[c] = val;
      }
    }
    const bufferView = this.pushView(new Uint8Array(buf));
    const idx = this.accessors.length;
    this.accessors.push(
      withBounds
        ? { bufferView, componentType: GLTF_FLOAT, count: vectors.length, type, min, max }
        : { bufferView, componentType: GLTF_FLOAT, count: vectors.length, type },
    );
    return idx;
  }

  addFloatScalars(values: readonly number[], withBounds: boolean): number {
    const buf = new ArrayBuffer(values.length * 4);
    const dv = new DataView(buf);
    let min = Infinity;
    let max = -Infinity;
    for (let i = 0; i < values.length; i++) {
      const val = canonF32(values[i]!);
      dv.setFloat32(i * 4, val, true);
      if (val < min) min = val;
      if (val > max) max = val;
    }
    const bufferView = this.pushView(new Uint8Array(buf));
    const idx = this.accessors.length;
    this.accessors.push(
      withBounds
        ? { bufferView, componentType: GLTF_FLOAT, count: values.length, type: 'SCALAR', min: [min], max: [max] }
        : { bufferView, componentType: GLTF_FLOAT, count: values.length, type: 'SCALAR' },
    );
    return idx;
  }

  addJointBytes(joints: readonly number[]): number {
    const bytes = new Uint8Array(joints.length * 4);
    for (let i = 0; i < joints.length; i++) {
      const b = joints[i]!;
      if (!Number.isInteger(b) || b < 0 || b > 255) throw new Error(`joint index ${b} out of u8 range`);
      bytes[i * 4] = b;
    }
    const bufferView = this.pushView(bytes);
    const idx = this.accessors.length;
    this.accessors.push({ bufferView, componentType: GLTF_UNSIGNED_BYTE, count: joints.length, type: 'VEC4' });
    return idx;
  }

  addIndices(indices: readonly number[], vertexCount: number): number {
    if (vertexCount <= 65535) {
      const buf = new ArrayBuffer(indices.length * 2);
      const dv = new DataView(buf);
      for (let i = 0; i < indices.length; i++) dv.setUint16(i * 2, indices[i]!, true);
      const bufferView = this.pushView(new Uint8Array(buf));
      const idx = this.accessors.length;
      this.accessors.push({ bufferView, componentType: GLTF_UNSIGNED_SHORT, count: indices.length, type: 'SCALAR' });
      return idx;
    }
    const buf = new ArrayBuffer(indices.length * 4);
    const dv = new DataView(buf);
    for (let i = 0; i < indices.length; i++) dv.setUint32(i * 4, indices[i]!, true);
    const bufferView = this.pushView(new Uint8Array(buf));
    const idx = this.accessors.length;
    this.accessors.push({ bufferView, componentType: GLTF_UNSIGNED_INT, count: indices.length, type: 'SCALAR' });
    return idx;
  }

  finish(): { readonly bytes: Uint8Array; readonly byteLength: number } {
    const byteLength = this.offset;
    const out = new Uint8Array(byteLength);
    let at = 0;
    for (const chunk of this.chunks) {
      out.set(chunk, at);
      at += chunk.byteLength;
    }
    return { bytes: out, byteLength };
  }
}

export function writeFigureGlb(input: FigureGlbInput): Uint8Array {
  const bin = new BinBuilder();
  const posAcc = bin.addFloatVectors(input.positions, 'VEC3', 3, true);
  const normAcc = bin.addFloatVectors(input.normals, 'VEC3', 3, false);
  const colAcc = bin.addFloatVectors(input.colors, 'VEC4', 4, false);
  const jointsAcc = bin.addJointBytes(input.joints);
  const weights: Vec4[] = input.joints.map(() => [1, 0, 0, 0]);
  const weightsAcc = bin.addFloatVectors(weights, 'VEC4', 4, false);
  const indicesAcc = bin.addIndices(input.indices, input.positions.length);

  // Column-major inverse of [W, h; 0, 1] is [W^T, -W^T * h; 0, 1].
  const ibms: number[][] = input.bones.map((_, b) => {
    const w = quatToMat(input.restWorldRotation[b]!);
    const h = input.restWorldPosition[b]!;
    const m = new Array<number>(16).fill(0);
    for (let c = 0; c < 3; c++) {
      for (let r = 0; r < 3; r++) {
        m[c * 4 + r] = w[c * 3 + r]!;
      }
    }
    for (let r = 0; r < 3; r++) {
      m[12 + r] = -(w[r]! * h[0] + w[3 + r]! * h[1] + w[6 + r]! * h[2]);
    }
    m[15] = 1;
    return m;
  });
  const ibmAcc = bin.addFloatVectors(ibms, 'MAT4', 16, false);

  const childrenOf: number[][] = input.bones.map(() => []);
  for (let b = 0; b < input.bones.length; b++) {
    const p = input.parents[b]!;
    if (p >= 0) childrenOf[p]!.push(b + 1);
  }

  const nodes: Record<string, unknown>[] = [{ mesh: 0, name: input.name, skin: 0 }];
  for (let b = 0; b < input.bones.length; b++) {
    const t = input.restLocalTranslation[b]!;
    const r = input.restLocalRotation[b]!;
    const node: Record<string, unknown> = {
      name: input.bones[b]!,
      rotation: [canonNum(r[0]), canonNum(r[1]), canonNum(r[2]), canonNum(r[3])],
      translation: [canonNum(t[0]), canonNum(t[1]), canonNum(t[2])],
    };
    if (childrenOf[b]!.length > 0) node.children = childrenOf[b]!;
    nodes.push(node);
  }

  const animations: Record<string, unknown>[] = [];
  for (const clip of input.clips) {
    const timeAcc = bin.addFloatScalars(clip.times, true);
    const channels: Record<string, unknown>[] = [];
    const samplers: Record<string, unknown>[] = [];
    if (clip.rootTranslations) {
      const trAcc = bin.addFloatVectors(clip.rootTranslations, 'VEC3', 3, false);
      const samplerIdx = samplers.length;
      samplers.push({ input: timeAcc, interpolation: 'LINEAR', output: trAcc });
      channels.push({ sampler: samplerIdx, target: { node: 1, path: 'translation' } });
    }
    const boneIds = [...clip.boneRotations.keys()].sort((a, b) => a - b);
    for (const b of boneIds) {
      const rots = clip.boneRotations.get(b)!;
      const rotAcc = bin.addFloatVectors(rots, 'VEC4', 4, false);
      const samplerIdx = samplers.length;
      samplers.push({ input: timeAcc, interpolation: 'LINEAR', output: rotAcc });
      channels.push({ sampler: samplerIdx, target: { node: b + 1, path: 'rotation' } });
    }
    animations.push({ channels, name: clip.name, samplers });
  }

  const binData = bin.finish();
  const gltf = {
    accessors: bin.accessors,
    animations,
    asset: { generator: 'mork-figures', version: '2.0' },
    bufferViews: bin.bufferViews,
    buffers: [{ byteLength: binData.byteLength }],
    meshes: [
      {
        name: input.name,
        primitives: [
          {
            attributes: {
              COLOR_0: colAcc,
              JOINTS_0: jointsAcc,
              NORMAL: normAcc,
              POSITION: posAcc,
              WEIGHTS_0: weightsAcc,
            },
            indices: indicesAcc,
            mode: 4,
          },
        ],
      },
    ],
    nodes,
    scene: 0,
    scenes: [{ extras: { mork: input.extras }, nodes: [0, 1] }],
    skins: [
      {
        inverseBindMatrices: ibmAcc,
        joints: input.bones.map((_, b) => b + 1),
        skeleton: 1,
      },
    ],
  };

  const jsonRaw = encodeUtf8(canonicalJson(gltf));
  const jsonPad = (4 - (jsonRaw.byteLength % 4)) % 4;
  const jsonChunkLen = jsonRaw.byteLength + jsonPad;
  const binPad = (4 - (binData.byteLength % 4)) % 4;
  const binChunkLen = binData.byteLength + binPad;
  const totalLen = 12 + 8 + jsonChunkLen + 8 + binChunkLen;

  const out = new Uint8Array(totalLen);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, 0x46546c67, true); // "glTF"
  dv.setUint32(4, 2, true);
  dv.setUint32(8, totalLen, true);
  dv.setUint32(12, jsonChunkLen, true);
  dv.setUint32(16, 0x4e4f534a, true); // "JSON"
  out.set(jsonRaw, 20);
  out.fill(0x20, 20 + jsonRaw.byteLength, 20 + jsonChunkLen);
  const binHead = 20 + jsonChunkLen;
  dv.setUint32(binHead, binChunkLen, true);
  dv.setUint32(binHead + 4, 0x004e4942, true); // "BIN\0"
  out.set(binData.bytes, binHead + 8);
  return out;
}
