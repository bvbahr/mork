# The wall check's reader (wall-check.sh). Reads Rust or C files as code: comments, and what strings
# and character literals hold, are not code, so a clock read named in either is not one. Prints, for
# each file it is given,
#   hit <path> <line>              a line of test code whose code matches `reads`
#   module <path> <line> <name>    a module test code declares and keeps in a file of its own (`mod
#                                  name;`), which is test code too; `=<path>` for its name when a
#                                  `path` attribute places it
# With whole=1 every line is test code. Otherwise only an item under `#[cfg(test)]` or `#[test]` is,
# from its attribute to the end of the item: the `}` that closes its body, or the `;` or `,` that
# ends an item without one. POSIX awk, as the build hosts' is mawk.

FNR == 1 {
    rust = FILENAME ~ /\.rs$/
    nested = 0      # how many block comments the reading is in (Rust's nest, C's do not)
    closing = ""    # what ends the string the reading is in, if any
    escapes = 0     # whether a backslash escapes in that string (not in a raw one)
    depth = 0       # brackets open: (, [ and {
    region = 0      # whether the reading is in a test item
    placed = ""     # where a `path` attribute places the next module declared
}

{
    code = strip($0)
    tested = region || whole
    scan(code)
    if (tested) {
        if (code ~ reads) print "hit", FILENAME, FNR
        declared(code)
    }
}

# strip(line): the line's code, with its comments left out and its strings and characters emptied.
# Keeps the state a string or block comment carries into the next line.
function strip(line,    out, at, length_of, two, rest, hashes) {
    out = ""
    at = 1
    length_of = length(line)
    while (at <= length_of) {
        two = substr(line, at, 2)
        if (nested > 0) {
            if (two == "*/") { nested--; at += 2; if (nested == 0) out = out " "; continue }
            if (rust && two == "/*") { nested++; at += 2; continue }
            at++
            continue
        }
        if (closing != "") {
            if (escapes && substr(line, at, 1) == "\\") { at += 2; continue }
            if (substr(line, at, length(closing)) == closing) { out = out "\""; at += length(closing); closing = ""; continue }
            at++
            continue
        }
        if (two == "//") break
        if (two == "/*") { nested = 1; at += 2; continue }
        rest = substr(line, at)
        if (rust && match(rest, /^b?r#*"/) && (at == 1 || substr(line, at - 1, 1) !~ /[A-Za-z0-9_]/)) {
            hashes = substr(rest, 1, RLENGTH)
            sub(/^b?r/, "", hashes)
            sub(/"$/, "", hashes)
            closing = "\"" hashes
            escapes = 0
            out = out "\""
            at += RLENGTH
            continue
        }
        if (substr(rest, 1, 1) == "\"") { closing = "\""; escapes = 1; out = out "\""; at++; continue }
        # A character, or in Rust a lifetime or a label, whose quote opens nothing.
        if (match(rest, /^'(\\.[^']*|[^\\'])'/)) { out = out "''"; at += RLENGTH; continue }
        out = out substr(rest, 1, 1)
        at++
    }
    return out
}

# scan(code): follows the brackets of a line's code, and a test item's start and end in it; a line a
# test item starts on is test code (`tested`).
function scan(code,    at, length_of, c) {
    length_of = length(code)
    for (at = 1; at <= length_of; at++) {
        c = substr(code, at, 1)
        if (!region && c == "#" && match(substr(code, at), /^#\[(cfg\(test\)|test)\]/)) {
            region = 1
            tested = 1
            base = depth
            opened = 0
            at += RLENGTH - 1
            continue
        }
        if (c == "{" || c == "(" || c == "[") {
            depth++
            if (region && c == "{" && depth == base + 1) opened = 1
        } else if (c == "}" || c == ")" || c == "]") {
            depth--
            if (region && (depth < base || (c == "}" && depth == base && opened))) region = 0
        } else if (region && depth == base && !opened && (c == ";" || c == ",")) {
            region = 0
        }
    }
}

# declared(code): each module the line declares and keeps in a file of its own, by its name, or as
# `=<path>` when a `path` attribute (on this line, from the raw text, or the one before) places it.
function declared(code,    rest, name) {
    if (match($0, /#\[path[ \t]*=[ \t]*"[^"]*"\]/)) {
        placed = substr($0, RSTART, RLENGTH)
        sub(/^[^"]*"/, "=", placed)
        sub(/"\]$/, "", placed)
    }
    rest = code
    while (match(rest, /(^|[^A-Za-z0-9_])mod[ \t]+[A-Za-z0-9_]+[ \t]*;/)) {
        name = substr(rest, RSTART, RLENGTH)
        sub(/^[^m]*mod[ \t]+/, "", name)
        sub(/[ \t]*;$/, "", name)
        if (placed != "") name = placed
        placed = ""
        print "module", FILENAME, FNR, name
        rest = substr(rest, RSTART + RLENGTH)
    }
}
