#ifndef CHUNK_LIGHT_MAT4_H
#define CHUNK_LIGHT_MAT4_H

/* Column-major 4x4 matrices and 3-vectors for camera-relative transforms, GL clip space. */

typedef struct Vec3 {
    float x, y, z;
} Vec3;

typedef struct Mat4 {
    float m[16];
} Mat4;

Vec3 vec3_add(Vec3 a, Vec3 b);
Vec3 vec3_sub(Vec3 a, Vec3 b);
Vec3 vec3_scale(Vec3 a, float s);
float vec3_dot(Vec3 a, Vec3 b);
Vec3 vec3_cross(Vec3 a, Vec3 b);
Vec3 vec3_normalize(Vec3 a);

/* The unit vector a yaw (around +y, 0 looks along +z) and pitch (up positive) look along. */
Vec3 vec3_from_angles(float yaw, float pitch);

Mat4 mat4_mul(Mat4 a, Mat4 b);
Mat4 mat4_perspective(float fov_y, float aspect, float near, float far);
/* A view from `eye` looking along unit `forward`, +y up. */
Mat4 mat4_look(Vec3 eye, Vec3 forward);
/* Whether the box from `lo` to `hi` may be inside the clip volume of `view_proj`: false only
   when it lies wholly outside one of its six planes. */
bool mat4_box_visible(Mat4 view_proj, Vec3 lo, Vec3 hi);

#endif
