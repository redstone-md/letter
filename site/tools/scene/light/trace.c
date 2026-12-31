/* Path tracer for tools/light.ts. trace <in> <out> <rays> <threads>
 * in: int triangles, int points; triangles as 9 floats; points as position and normal (6 floats). out: one float per point. */
#include <math.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { float x, y, z; } V;
typedef struct { V a, e1, e2, n, c; } Tri;
typedef struct { V lo, hi; int left, count, axis; } Node;

static Tri *tri; static Node *node; static float *point, *result;
static int triangles, points, nodes, rays, threads;

static V sub(V a, V b) { return (V){a.x - b.x, a.y - b.y, a.z - b.z}; }
static V add(V a, V b, float k) { return (V){a.x + b.x * k, a.y + b.y * k, a.z + b.z * k}; }
static float dot(V a, V b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static V cross(V a, V b) { return (V){a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x}; }
static V unit(V a) { float l = 1 / sqrtf(dot(a, a) + 1e-20f); return (V){a.x * l, a.y * l, a.z * l}; }

static int axis;
static int by_axis(const void *a, const void *b) {
  float d = (&((const Tri *)a)->c.x)[axis] - (&((const Tri *)b)->c.x)[axis];
  return d < 0 ? -1 : d > 0;
}
static void grow(Node *n, V p) {
  n->lo = (V){fminf(n->lo.x, p.x), fminf(n->lo.y, p.y), fminf(n->lo.z, p.z)};
  n->hi = (V){fmaxf(n->hi.x, p.x), fmaxf(n->hi.y, p.y), fmaxf(n->hi.z, p.z)};
}
static void build(int id, int from, int count) {
  Node *n = &node[id];
  n->lo = (V){1e9f, 1e9f, 1e9f}; n->hi = (V){-1e9f, -1e9f, -1e9f};
  for (int i = from; i < from + count; i++) {
    grow(n, tri[i].a); grow(n, add(tri[i].a, tri[i].e1, 1)); grow(n, add(tri[i].a, tri[i].e2, 1));
  }
  if (count <= 4) { n->left = from; n->count = count; return; }
  V d = sub(n->hi, n->lo);
  axis = d.x > d.y && d.x > d.z ? 0 : d.y > d.z ? 1 : 2;
  qsort(tri + from, count, sizeof(Tri), by_axis);
  n->count = 0; n->axis = axis; n->left = nodes; nodes += 2;
  int left = n->left;
  build(left, from, count / 2);
  build(left + 1, from + count / 2, count - count / 2);
}

static float hit(V o, V d, Tri **which) {
  float best = 1e9f, ix = 1 / d.x, iy = 1 / d.y, iz = 1 / d.z;
  int stack[64], top = 0;
  stack[top++] = 0;
  while (top) {
    Node *n = &node[stack[--top]];
    float a = (n->lo.x - o.x) * ix, b = (n->hi.x - o.x) * ix, c = (n->lo.y - o.y) * iy, e = (n->hi.y - o.y) * iy, f = (n->lo.z - o.z) * iz, g = (n->hi.z - o.z) * iz;
    float near = fmaxf(fmaxf(fminf(a, b), fminf(c, e)), fminf(f, g)), far = fminf(fminf(fmaxf(a, b), fmaxf(c, e)), fmaxf(f, g));
    if (far < fmaxf(near, 0) || near > best) continue;
    if (!n->count) { int back = (&d.x)[n->axis] > 0; stack[top++] = n->left + back; stack[top++] = n->left + !back; continue; }
    for (int i = n->left; i < n->left + n->count; i++) {
      Tri *t = &tri[i];
      V p = cross(d, t->e2);
      float det = dot(t->e1, p);
      if (fabsf(det) < 1e-9f) continue;
      float k = 1 / det;
      V s = sub(o, t->a);
      float u = dot(s, p) * k;
      if (u < 0 || u > 1) continue;
      V q = cross(s, t->e1);
      float v = dot(d, q) * k;
      if (v < 0 || u + v > 1) continue;
      float l = dot(t->e2, q) * k;
      if (l > 1e-4f && l < best) { best = l; *which = t; }
    }
  }
  return best;
}

/* A light room with a large soft box at the upper left, before the heap. */
static float sky(V d) {
  float box = fmaxf(0, (dot(d, (V){-0.532f, 0.697f, 0.484f}) - 0.62f) / 0.38f);
  return 0.50f + 0.4f * fmaxf(0, d.y) + 0.16f * fmaxf(0, d.z) + 1.5f * box * box * (3 - 2 * box);
}

static float next(uint32_t *s) { *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; return (*s >> 8) / 16777216.0f; }

static void *work(void *arg) {
  int part = (int)(intptr_t)arg;
  uint32_t s = 7919u * (part + 1);
  for (int i = part; i < points; i += threads) {
    float sum = 0;
    for (int r = 0; r < rays; r++) {
      V o = *(V *)(point + i * 6), n = *(V *)(point + i * 6 + 3);
      float weight = 1;
      for (int bounce = 0; bounce < 4; bounce++) {
        float z = next(&s) * 2 - 1, f = next(&s) * 6.2831853f, k = sqrtf(1 - z * z);
        V d = unit(add((V){k * cosf(f), k * sinf(f), z}, n, 1));
        o = add(o, n, 0.004f);
        Tri *t = 0;
        float l = hit(o, d, &t);
        if (!t) { sum += weight * (d.y < 0 ? 0.6f : sky(d)); break; }
        weight *= 0.8f;
        o = add(o, d, l);
        n = dot(t->n, d) > 0 ? (V){-t->n.x, -t->n.y, -t->n.z} : t->n;
      }
    }
    result[i] = sum / rays;
  }
  return 0;
}

int main(int argc, char **argv) {
  if (argc < 5) return 1;
  FILE *f = fopen(argv[1], "rb");
  if (!f || fread(&triangles, 4, 1, f) != 1 || fread(&points, 4, 1, f) != 1) return 1;
  tri = malloc(sizeof(Tri) * triangles); node = malloc(sizeof(Node) * 2 * triangles);
  for (int i = 0; i < triangles; i++) {
    V v[3];
    if (fread(v, 4, 9, f) != 9) return 1;
    tri[i].a = v[0]; tri[i].e1 = sub(v[1], v[0]); tri[i].e2 = sub(v[2], v[0]);
    tri[i].n = unit(cross(tri[i].e1, tri[i].e2));
    tri[i].c = add(v[0], add(tri[i].e1, tri[i].e2, 1), 1 / 3.0f);
  }
  point = malloc(24 * (size_t)points); result = malloc(4 * (size_t)points);
  if (fread(point, 4, 6 * (size_t)points, f) != 6 * (size_t)points) return 1;
  fclose(f);
  rays = atoi(argv[3]); threads = atoi(argv[4]);
  nodes = 1; build(0, 0, triangles);
  pthread_t t[64];
  for (int i = 0; i < threads; i++) pthread_create(&t[i], 0, work, (void *)(intptr_t)i);
  for (int i = 0; i < threads; i++) pthread_join(t[i], 0);
  f = fopen(argv[2], "wb");
  fwrite(result, 4, points, f);
  return fclose(f);
}
