#ifndef NODE_ID_H
#define NODE_ID_H

#include <stddef.h>
#include <stdint.h>

// Stable 64-bit identities for UI nodes, made by C rather than taken from script text, so a
// script cannot hand Dear ImGui an empty, colliding or "###"-reset id. An explicit id hashes its
// kind and every byte, so :x and "x", or "a\0b" and "a\0c", stay distinct; a node without one
// takes its path from the root.

typedef enum { NODE_ID_KEYWORD = 1, NODE_ID_STRING = 2, NODE_ID_TITLE = 3 } NodeIdKind;

// The path id of the tree's root.
enum { NODE_ID_ROOT = 0 };

uint64_t node_id_explicit(NodeIdKind kind, const uint8_t *bytes, size_t length);

// The path id of a node's `index`th child.
uint64_t node_id_child(uint64_t parent, uint32_t index);

#endif
