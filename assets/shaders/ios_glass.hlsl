Texture2D backdropTex : register(t0);
SamplerState linearClamp : register(s0);

cbuffer GlassParams : register(b0) {
    float2 resolution;
    float  cornerRadius;
    float  refractionStrength;
    float4 tintColor;
    float4 rimColor;
    float  blurRadius;
    float  saturation;
    float2 _pad0;
    float4 capsuleRect;
};

struct PSIn {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float sdRoundedBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float4 main_ps(PSIn i) : SV_TARGET {
    float2 px = i.uv * resolution;
    float2 halfSize = capsuleRect.zw * 0.5;
    float2 centered = (px - capsuleRect.xy) - halfSize;
    float d = sdRoundedBox(centered, halfSize - 1.0, cornerRadius);
    float alphaMask = saturate(0.65 - d);
    if (alphaMask <= 0.001) {
        discard;
    }

    float2 texel = (blurRadius * 1.45) / resolution;
    float3 blurCol = backdropTex.Sample(linearClamp, i.uv).rgb * 0.2;
    static const float2 offsets[8] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0), float2(1.0, 1.0),
        float2(-2.0,  0.0), float2(2.0,  0.0), float2( 0.0,-2.0), float2(0.0, 2.0)
    };
    [unroll]
    for (int k = 0; k < 8; ++k) {
        blurCol += backdropTex.Sample(linearClamp, saturate(i.uv + offsets[k] * texel)).rgb * 0.1;
    }

    float luma = dot(blurCol, float3(0.2126, 0.7152, 0.0722));
    blurCol = lerp(float3(luma, luma, luma), blurCol, saturation);

    float localY = saturate((px.y - capsuleRect.y) / max(capsuleRect.w, 1.0));
    float3 color = lerp(blurCol, tintColor.rgb, tintColor.a);
    color += float3(1.0, 1.0, 1.0) * (pow(1.0 - localY, 2.2) * 0.09);

    float rim = smoothstep(-2.0, -0.2, d) * (0.3 + 0.7 * (1.0 - localY));
    color += rimColor.rgb * (rim * rimColor.a * 0.65);

    return float4(saturate(color) * alphaMask, alphaMask);
}
