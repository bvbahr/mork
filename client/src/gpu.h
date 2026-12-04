#ifndef MORK_CLIENT_GPU_H
#define MORK_CLIENT_GPU_H

/* Prints the one line that says which GPU draws, for the stamp of the run to pick up:
   `gpu vendor <v> | renderer <r> | version <ver>`. Call once the graphics context exists. Where the
   backend cannot be asked for its adapter, the line says so instead of guessing. */
void gpu_report(void);

#endif
