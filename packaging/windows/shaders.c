/* Compiles the shaders of gpui_renderer_d3d11 into the folder it is started in,
 * with the entry points, profiles and optimisation of that crate's build.rs.
 * It stands in for fxc.exe, which has no package of its own. */
#include <windows.h>
#include <d3dcompiler.h>
#include <stdio.h>

static const char *MODULES[] = {
    "quad", "opaque_quad", "shadow", "path_tile", "underline",
    "monochrome_sprite", "subpixel_sprite", "polychrome_sprite",
};
/* Entry point, file and profile. */
static const char *STAGES[][3] = {{"vertex", "vs", "vs_4_1"}, {"fragment", "ps", "ps_4_1"}};

static int compile(const char *module, const char *const stage[3])
{
    char entry[64], file[64];
    ID3DBlob *code = NULL, *messages = NULL;
    snprintf(entry, sizeof entry, "%s_%s", module, stage[0]);
    snprintf(file, sizeof file, "%s_%s.cso", module, stage[1]);
    HRESULT result = D3DCompileFromFile(L"shaders.hlsl", NULL, D3D_COMPILE_STANDARD_FILE_INCLUDE,
                                        entry, stage[2], D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &code, &messages);
    if (FAILED(result)) {
        fprintf(stderr, "%s: %#lx %s\n", entry, (unsigned long)result,
                messages ? (const char *)messages->lpVtbl->GetBufferPointer(messages) : "");
        return 0;
    }
    FILE *output = fopen(file, "wb");
    size_t size = code->lpVtbl->GetBufferSize(code);
    if (!output)
        return 0;
    size_t written = fwrite(code->lpVtbl->GetBufferPointer(code), 1, size, output);
    return fclose(output) == 0 && written == size;
}

int main(void)
{
    for (size_t module = 0; module < ARRAYSIZE(MODULES); module++)
        for (size_t stage = 0; stage < ARRAYSIZE(STAGES); stage++)
            if (!compile(MODULES[module], STAGES[stage]))
                return 1;
    return 0;
}
