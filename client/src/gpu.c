#include "gpu.h"

#include <stdio.h>

#if defined(SOKOL_GLCORE)

#include <GL/gl.h>

static const char *gl_text(GLenum name)
{
    const char *text = (const char *)glGetString(name);
    return text != nullptr ? text : "unknown";
}

void gpu_report(void)
{
    printf("gpu vendor %s | renderer %s | version %s\n", gl_text(GL_VENDOR), gl_text(GL_RENDERER), gl_text(GL_VERSION));
    fflush(stdout);
}

#elif defined(SOKOL_D3D11)

#define COBJMACROS
#include <d3d11.h>
#include <dxgi.h>
#include <windows.h>

#include "sokol_app.h"

/* The adapter that the swap chain's device draws on, by its description; "unknown" when any step of
   asking fails. sokol_app hands out the swap chain, and the device is reached through it. */
void gpu_report(void)
{
    /* The description is 128 wide characters, each at most three bytes of UTF-8, and a terminator. */
    char renderer[3 * 128 + 1] = "unknown";
    unsigned vendor_id = 0;
    unsigned feature_level = 0;
    IDXGISwapChain *chain = (IDXGISwapChain *)sapp_d3d11_get_swap_chain();
    ID3D11Device *device = nullptr;
    IDXGIDevice *dxgi_device = nullptr;
    IDXGIAdapter *adapter = nullptr;
    if (chain != nullptr && SUCCEEDED(IDXGISwapChain_GetDevice(chain, &IID_ID3D11Device, (void **)&device))) {
        feature_level = (unsigned)ID3D11Device_GetFeatureLevel(device);
        if (SUCCEEDED(ID3D11Device_QueryInterface(device, &IID_IDXGIDevice, (void **)&dxgi_device))
            && SUCCEEDED(IDXGIDevice_GetAdapter(dxgi_device, &adapter))) {
            DXGI_ADAPTER_DESC desc;
            if (SUCCEEDED(IDXGIAdapter_GetDesc(adapter, &desc))) {
                vendor_id = desc.VendorId;
                if (WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, renderer, (int)sizeof renderer, nullptr,
                                        nullptr) == 0) {
                    snprintf(renderer, sizeof renderer, "unknown");
                }
            }
            IDXGIAdapter_Release(adapter);
        }
        if (dxgi_device != nullptr) {
            IDXGIDevice_Release(dxgi_device);
        }
        ID3D11Device_Release(device);
    }
    printf("gpu vendor 0x%04x | renderer %s | version Direct3D 11 feature level 0x%x\n", vendor_id, renderer,
           feature_level);
    fflush(stdout);
}

#else
#error "gpu_report has no way to ask this graphics backend for its adapter"
#endif
