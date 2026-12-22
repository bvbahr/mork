#include "gpu_errors.h"

bool gpu_errors_read(GpuErrorRead next, bool *out_of_memory)
{
    for (int i = 0; i < GPU_ERROR_READS; i++) {
        unsigned error = next();
        if (error == GPU_NO_ERROR) {
            return true;
        }
        if (error == GPU_CONTEXT_LOST) {
            return false;
        }
        *out_of_memory = *out_of_memory || error == GPU_OUT_OF_MEMORY;
    }
    return false;
}

bool gpu_errors_clear(GpuErrorRead next)
{
    bool ignored = false;
    return gpu_errors_read(next, &ignored);
}

bool gpu_errors_failed(GpuErrorRead next)
{
    bool out_of_memory = false;
    return !gpu_errors_read(next, &out_of_memory) || out_of_memory;
}
