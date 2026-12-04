// Derives a content folder from another: `node content-variant.mjs <content> <variant.json> <out>`.
// A variant names, by file, only the values it changes, so that it never drifts from the content it
// is made from; a value it names that the content lacks is an error, as it would change nothing.
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [from, variantPath, to] = process.argv.slice(2);
if (to === undefined) {
    console.error("usage: content-variant.mjs <content> <variant.json> <out>");
    process.exit(2);
}

const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

// `base` with each value `change` names put in its place, objects merged key by key.
function changed(base, change, where) {
    const out = { ...base };
    for (const [key, value] of Object.entries(change)) {
        const at = `${where}.${key}`;
        if (!Object.hasOwn(base, key)) {
            throw new Error(`the variant changes ${at}, which the content does not have`);
        }
        out[key] = isObject(value) && isObject(base[key]) ? changed(base[key], value, at) : value;
    }
    return out;
}

const variant = JSON.parse(readFileSync(variantPath, "utf8"));
rmSync(to, { recursive: true, force: true });
cpSync(from, to, { recursive: true });
for (const [file, change] of Object.entries(variant)) {
    const path = join(to, file);
    const content = JSON.parse(readFileSync(path, "utf8"));
    writeFileSync(path, JSON.stringify(changed(content, change, file), null, 2) + "\n");
}
