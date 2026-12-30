---
created: 2026-12-28
---

# B-I6DYU2P5OWB6DSD4 wall-check.sh looks in the wrong folder for a test module inside an inline module

## Why
`scripts/wall-check.sh` finds a file's tests by following its module declarations to files. A test module declared inside an inline module (`mod outer { mod tests; }`) lies in the folder of that inline module, and the script looks beside the file instead. The check then refuses the commit and says that it cannot find the module, though the code is right. A file of the same name beside the outer one would be read in its place. Nothing in the tree is written so today.

## Done-when
- A test module declared inside an inline module is found where rustc finds it, and wall-check-test.sh shows it with a wall window that has to be refused

## Notes
TODO
