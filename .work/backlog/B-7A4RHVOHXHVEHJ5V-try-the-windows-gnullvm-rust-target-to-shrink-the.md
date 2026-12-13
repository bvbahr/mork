---
created: 2026-12-08
---

# B-7A4RHVOHXHVEHJ5V Try the windows-gnullvm Rust target to shrink the linker wrapper

## Why
The zig linker wrapper strips the GNU target's mingw and unwinder names by flag, which breaks quietly when rustc changes its link lines (D-25NNWIRHCCKJBMSL). The windows-gnullvm target matches zig's LLVM runtime model and may need little or no wrapper; whoever next touches the Windows build has it.

## Notes
Try x86_64-pc-windows-gnullvm through build.sh windows and CI's windows and windows-run jobs; keep it if the wrapper shrinks and the cross-built tests pass on Windows.
