// FP32, SDR, one input and no history. The host supplies the exact client crop.
Texture2D<float4> image : register(t0);
SamplerState linearClamp : register(s0);
struct Vertex { float4 position : SV_Position; float2 uv : TEXCOORD0; };
Vertex vsMain(uint id : SV_VertexID) {
    Vertex v;
    float2 uv = float2((id << 1) & 2, id & 2);
    v.position = float4(uv * float2(2,-2) + float2(-1,1), 0, 1);
    v.uv = uv;
    return v;
}
float3 readPixel(float2 p) {
    return image.SampleLevel(linearClamp, clamp(p, ORIGIN + 0.5, ORIGIN + SIZE - 0.5) * INV_TEX, 0).rgb;
}
float4 psMain(Vertex v) : SV_Target {
    float2 p = ORIGIN + v.uv * SIZE - 0.5;
    float2 base = floor(p);
    float2 t = p - base;
    float2 a = 0.5 * t * (1.0 - t);
    // Fold the positive pair of the Catmull-Rom kernel into one bilinear fetch.
    float2 mid = base + 0.5 + t + (2.0*t - 1.0) * a / (1.0 + a);
    float3 c = readPixel(mid);
#if FAST
    return float4(c, 1);
#else
    float3 l = readPixel(float2(base.x - 0.5, mid.y));
    float3 r = readPixel(float2(base.x + 2.5, mid.y));
    float3 u = readPixel(float2(mid.x, base.y - 0.5));
    float3 d = readPixel(float2(mid.x, base.y + 2.5));
    // Fold the outer pair on each axis. Omit the small cross term and preserve DC.
    float3 x = c - lerp(l, r, t.x);
    float3 y = c - lerp(u, d, t.y);
    float3 detail = (a.x*x + a.y*y) * 1.25;
    // Soft knee on strong transitions protects HUD and fence edges.
    float peak = max(abs(detail.r), max(abs(detail.g), abs(detail.b)));
    return float4(saturate(c + detail / (1.0 + 4.0*peak)), 1.0);
#endif
}
