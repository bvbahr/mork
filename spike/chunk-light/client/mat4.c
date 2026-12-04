#include "mat4.h"

#include <math.h>

Vec3 vec3_add(Vec3 a, Vec3 b)
{
    return (Vec3){ a.x + b.x, a.y + b.y, a.z + b.z };
}

Vec3 vec3_sub(Vec3 a, Vec3 b)
{
    return (Vec3){ a.x - b.x, a.y - b.y, a.z - b.z };
}

Vec3 vec3_scale(Vec3 a, float s)
{
    return (Vec3){ a.x * s, a.y * s, a.z * s };
}

float vec3_dot(Vec3 a, Vec3 b)
{
    return a.x * b.x + a.y * b.y + a.z * b.z;
}

Vec3 vec3_cross(Vec3 a, Vec3 b)
{
    return (Vec3){ a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x };
}

Vec3 vec3_normalize(Vec3 a)
{
    float length = sqrtf(vec3_dot(a, a));
    return length > 0.0f ? vec3_scale(a, 1.0f / length) : a;
}

Vec3 vec3_from_angles(float yaw, float pitch)
{
    return (Vec3){ cosf(pitch) * sinf(yaw), sinf(pitch), cosf(pitch) * cosf(yaw) };
}

Mat4 mat4_mul(Mat4 a, Mat4 b)
{
    Mat4 r;
    for (int c = 0; c < 4; c++) {
        for (int row = 0; row < 4; row++) {
            float s = 0.0f;
            for (int k = 0; k < 4; k++) {
                s += a.m[k * 4 + row] * b.m[c * 4 + k];
            }
            r.m[c * 4 + row] = s;
        }
    }
    return r;
}

Mat4 mat4_perspective(float fov_y, float aspect, float near, float far)
{
    float f = 1.0f / tanf(fov_y * 0.5f);
    return (Mat4){ .m = {
                       f / aspect, 0, 0, 0,
                       0, f, 0, 0,
                       0, 0, (far + near) / (near - far), -1,
                       0, 0, 2.0f * far * near / (near - far), 0,
                   } };
}

Mat4 mat4_look(Vec3 eye, Vec3 forward)
{
    Vec3 f = vec3_normalize(forward);
    /* Straight up or down has no right vector from +y; any horizontal one will do. */
    Vec3 up = fabsf(f.y) > 0.999f ? (Vec3){ 0, 0, 1 } : (Vec3){ 0, 1, 0 };
    Vec3 s = vec3_normalize(vec3_cross(f, up));
    Vec3 u = vec3_cross(s, f);
    return (Mat4){ .m = {
                       s.x, u.x, -f.x, 0,
                       s.y, u.y, -f.y, 0,
                       s.z, u.z, -f.z, 0,
                       -vec3_dot(s, eye), -vec3_dot(u, eye), vec3_dot(f, eye), 1,
                   } };
}

bool mat4_box_visible(Mat4 view_proj, Vec3 lo, Vec3 hi)
{
    const float *m = view_proj.m;
    /* Planes from the rows (Gribb-Hartmann): w + x, w - x, w + y, w - y, w + z, w - z. */
    for (int p = 0; p < 6; p++) {
        int row = p / 2;
        float sign = p % 2 == 0 ? 1.0f : -1.0f;
        float a = m[3] + sign * m[row];
        float b = m[7] + sign * m[4 + row];
        float c = m[11] + sign * m[8 + row];
        float d = m[15] + sign * m[12 + row];
        /* The box corner furthest along the plane's normal. */
        float x = a >= 0.0f ? hi.x : lo.x;
        float y = b >= 0.0f ? hi.y : lo.y;
        float z = c >= 0.0f ? hi.z : lo.z;
        if (a * x + b * y + c * z + d < 0.0f) {
            return false;
        }
    }
    return true;
}
