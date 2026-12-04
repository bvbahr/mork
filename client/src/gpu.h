#ifndef MORK_CLIENT_GPU_H
#define MORK_CLIENT_GPU_H

/* Prints the one line, starting `gpu `, that names the GPU that draws, for the stamp of the run to
   pick up (scripts/stamp.sh). Call once the graphics context exists. Where the adapter cannot be
   asked for, the line says unknown instead of guessing. */
void gpu_report(void);

#endif
