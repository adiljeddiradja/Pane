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
    float4 capsuleRect; // x, y, w, h in physical pixels
};

struct PSIn {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float sdRoundedBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float3 adjustSaturation(float3 c, float sat) {
    float luma = dot(c, float3(0.2126, 0.7152, 0.722 * 0.1));
    luma = dot(c, float3(0.2126, 0.7152, 0.0722));
    return lerp(float3(luma, luma, luma), c, sat);
}

float4 main_ps(PSIn i) : SV_TARGET {
    float2 px = i.uv * resolution;
    float2 capOrigin = capsuleRect.xy;
    float2 capSize = capsuleRect.zw;
    float2 halfSize = capSize * 0.5;
    float2 centered = (px - capOrigin) - halfSize;

    float d = sdRoundedBox(centered, halfSize - 1.0, cornerRadius);
    float alphaMask = saturate(0.65 - d);
    if (alphaMask <= 0.001) {
        discard;
    }

    // Surface normal approximation for convex Liquid Glass lens refraction at capsule edges
    float2 eps = float2(1.2, 0.0);
    float2 grad = normalize(float2(
        sdRoundedBox(centered + eps.xy, halfSize - 1.0, cornerRadius) - sdRoundedBox(centered - eps.xy, halfSize - 1.0, cornerRadius),
        sdRoundedBox(centered + eps.yx, halfSize - 1.0, cornerRadius) - sdRoundedBox(centered - eps.yx, halfSize - 1.0, cornerRadius)
    ) + 1e-5);

    float edgeFactor = smoothstep(-cornerRadius * 0.92, 0.0, d);
    float2 refractOffset = grad * (edgeFactor * edgeFactor * refractionStrength) / resolution;
    float2 chroma = refractOffset * 0.28;
    float2 baseUv = saturate(i.uv - refractOffset);

    // 13-tap smooth frosted glass blur with subtle chromatic edge dispersion
    float2 texel = blurRadius / resolution;
    float3 accR = backdropTex.Sample(linearClamp, saturate(baseUv + chroma)).rgb * 0.20;
    float3 accG = backdropTex.Sample(linearClamp, baseUv).rgb * 0.20;
    float3 accB = backdropTex.Sample(linearClamp, saturate(baseUv - chroma)).rgb * 0.20;

    static const float2 offsets[8] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0), float2(1.0, 1.0),
        float2(-1.8,  0.0), float2(1.8,  0.0), float2( 0.0,-1.8), float2(0.0, 1.8)
    };
    [unroll]
    for (int k = 0; k < 8; ++k) {
        float2 o = offsets[k] * texel;
        accR += backdropTex.Sample(linearClamp, saturate(baseUv + chroma + o)).rgb * 0.10;
        accG += backdropTex.Sample(linearClamp, saturate(baseUv + o)).rgb * 0.10;
        accB += backdropTex.Sample(linearClamp, saturate(baseUv - chroma + o)).rgb * 0.10;
    }

    float3 refracted = adjustSaturation(float3(accR.r, accG.g, accB.b), saturation);

    // Local vertical coordinate inside capsule (0 = top, 1 = bottom)
    float localY = saturate((px.y - capOrigin.y) / max(capSize.y, 1.0));

    // Blend subtle dark glass tint + top ambient sheen (gives 3D depth instead of flat fill)
    float3 color = lerp(refracted, tintColor.rgb, tintColor.a);
    float topSheen = pow(1.0 - localY, 2.4) * 0.11;
    float bottomBounce = pow(localY, 3.0) * 0.05;
    color += float3(1.0, 1.0, 1.0) * (topSheen + bottomBounce);

    // Luminous 3D Fresnel specular rim (brightest on top & bottom curved bevels)
    float rimMask = smoothstep(-2.4, -0.25, d) * smoothstep(0.65, -0.35, d);
    float rimWeight = (pow(1.0 - localY, 1.5) * 0.75 + pow(localY, 2.0) * 0.35 + 0.22);
    color += rimColor.rgb * (rimMask * rimColor.a * rimWeight);

    return float4(saturate(color) * alphaMask, alphaMask);
}
