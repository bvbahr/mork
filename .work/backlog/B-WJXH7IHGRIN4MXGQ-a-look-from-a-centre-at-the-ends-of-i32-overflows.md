---
created: 2026-12-22
---

# B-WJXH7IHGRIN4MXGQ A look from a centre at the ends of i32 overflows in the replica

## Why
`mork_core_look_from` takes any centre, and the replica's walk adds and subtracts around it unchecked, so a centre such as `i32::MAX` aborts the core: on main at the next pump, since view-walk (U-LBY4KRMMTYHVHEGV) in the look itself (`Span::around`). No camera of the client comes near, so it costs a wrong caller of the C API an abort in place of an error.

## Done-when
- A centre whose view the arithmetic cannot bear is refused with `MorkResult_BadArgument`, and the pumps go on, with a test at both ends of each axis
- A camera just outside the world's heights is still served: content may put the eyes at the very top of a body, so a flyer at the ceiling looks from the chunk above it (the test covers it)

## Notes
- Refusing every centre outside the world was tried and taken back (1aa25d14, 344f71ae on task/view-walk): it ends the visit of that flyer. A viewpoint of content may lie outside the heights too.
