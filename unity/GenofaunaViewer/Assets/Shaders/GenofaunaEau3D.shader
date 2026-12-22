Shader "Genofauna/Eau3D"
{
    Properties
    {
        _CouleurProfonde ("Couleur profonde", Color) = (0.04, 0.17, 0.36, 0.90)
        _CouleurSurface ("Couleur surface", Color) = (0.12, 0.52, 0.72, 0.76)
        _VaguesEchelle ("Echelle vagues", Float) = 0.22
        _VaguesVitesse ("Vitesse vagues", Float) = 1.15
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Transparent"
            "RenderType" = "Transparent"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Back
        ZWrite Off
        ZTest LEqual
        Blend SrcAlpha OneMinusSrcAlpha

        Pass
        {
            Name "GenofaunaEau3D"

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
                half4 _CouleurProfonde;
                half4 _CouleurSurface;
                float _VaguesEchelle;
                float _VaguesVitesse;
            CBUFFER_END

            float4 _GfSoleilDir;
            float4 _GfSoleilCouleur;
            float4 _GfCielCouleur;
            float4 _GfBrouillardCouleur;
            float _GfBrouillardDensite;
            float _GfModeSphere;

            struct Attributes
            {
                float4 positionOS : POSITION;
                float4 color : COLOR;
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                half4 color : COLOR;
            };

            Varyings Vert(Attributes input)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(input.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.color = input.color;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 versCam = _WorldSpaceCameraPos.xyz - input.positionWS;
                float dist = length(versCam);
                float3 v = versCam / max(dist, 0.0001);

                bool estSphere = _GfModeSphere > 0.5;
                float3 upEau = estSphere ? normalize(input.positionWS) : float3(0.0, 1.0, 0.0);

                // Repère tangent local sur la sphère ou le plan plat.
                float3 refA = abs(upEau.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                float3 t1 = normalize(cross(refA, upEau));
                float3 t2 = cross(upEau, t1);

                // Atténue les vagues haute fréquence à grande distance (zéro moiré orbital).
                float atten = 1.0 / (1.0 + dist * 0.0055);
                float t = _Time.y * _VaguesVitesse;
                float3 p = input.positionWS * (_VaguesEchelle * 0.52);

                // Vagues 3D multi-directionnelles sans couture sur la sphère !
                float w1 = sin(dot(p, float3(0.93, 0.61, 0.41)) + t);
                float w2 = cos(dot(p, float3(-0.37, 0.77, 1.12)) + t * 0.82);
                float w3 = sin(dot(p, float3(0.48, -0.52, -0.84)) - t * 0.58);
                float w4 = cos(dot(p * 2.4, float3(0.81, -0.63, 0.72)) + t * 1.45);
                float onde = (w1 * 0.38 + w2 * 0.30 + w3 * 0.20 + w4 * 0.12) * atten;

                float dw1 = (w1 - w2 + 0.55 * w4) * 0.048 * atten;
                float dw2 = (w2 + w3 - 0.55 * w4) * 0.048 * atten;
                float3 n = normalize(upEau + t1 * dw1 + t2 * dw2);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 h = normalize(l + v);

                float jourHemi = estSphere ? smoothstep(-0.25, 0.25, dot(upEau, l)) : 1.0;
                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.4);

                // Caustiques solaires fines et miroitement de crêtes visibles de près.
                float caust = pow(saturate(0.5 + 0.5 * sin(w1 * 2.8 + w2 * 2.6 + w4 * 1.3)), 4.2) * atten * (1.0 - fresnel) * jourHemi;
                float ecume = smoothstep(0.66, 0.94, onde + 0.25 * w4) * atten * 0.28 * jourHemi;

                // Double reflet spéculaire : miroitement large + étincelles solaires cristallines.
                float ndh = saturate(dot(n, h));
                float specFin = pow(ndh, 165.0) * (1.45 * atten + 0.32) * jourHemi;
                float specLarge = pow(ndh, 26.0) * 0.30 * jourHemi;

                // Couleur de l'eau : turquoise lumineux en vue plongeante / bleu abyssal au large.
                float3 teinteBase = lerp(_CouleurProfonde.rgb, _CouleurSurface.rgb, saturate(0.46 + 0.34 * onde)) * input.color.rgb;
                teinteBase += float3(0.12, 0.34, 0.38) * (caust * 0.68);
                teinteBase = lerp(teinteBase, float3(0.86, 0.94, 0.98), ecume);

                float3 lum = _GfCielCouleur.rgb * 0.78 + _GfSoleilCouleur.rgb * (0.72 * lerp(0.16, 1.05, jourHemi));
                float3 eclaire = teinteBase * lum;

                // Reflet du ciel par effet Fresnel.
                float3 refletCiel = lerp(_GfCielCouleur.rgb * 0.55, _GfCielCouleur.rgb * 1.35 + float3(0.08, 0.14, 0.22), jourHemi);
                eclaire = lerp(eclaire, refletCiel, fresnel * 0.58);
                eclaire += _GfSoleilCouleur.rgb * (specFin + specLarge);

                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                eclaire = lerp(eclaire, _GfBrouillardCouleur.rgb, saturate(fog * 0.80));

                // Transparente de près en plongée (pour bien voir les poissons !), plus opaque vers l'horizon.
                float alphaProche = lerp(0.56, 0.86, saturate(dist / 220.0));
                float alpha = saturate(lerp(alphaProche, 0.94, fresnel) * input.color.a);
                return half4(eclaire, alpha);
            }
            ENDHLSL
        }
    }
}
