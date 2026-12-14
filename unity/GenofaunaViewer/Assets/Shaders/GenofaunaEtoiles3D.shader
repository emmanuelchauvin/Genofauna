Shader "Genofauna/Etoiles3D"
{
    Properties
    {
        _Densite ("Densite etoiles", Float) = 190.0
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Background+10"
            "RenderType" = "Opaque"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Front
        ZWrite Off
        ZTest LEqual
        Blend Off

        Pass
        {
            Name "GenofaunaEtoiles3D"

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
                float _Densite;
            CBUFFER_END

            float4 _GfSoleilDir;
            float4 _GfCielJourCouleur;
            float4 _GfHorizonJourCouleur;
            float _GfLumiereJour;
            float _GfRayonSphere;

            struct Attributes
            {
                float4 positionOS : POSITION;
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 dir : TEXCOORD0;
            };

            float Hash31(float3 p)
            {
                p = frac(p * float3(0.1031, 0.1030, 0.0973));
                p += dot(p, p.yxz + 33.33);
                return frac((p.x + p.y) * p.z);
            }

            float3 CoucheEtoiles(float3 d, float echelle, float seuil, float brillance)
            {
                float3 g = d * echelle;
                float3 cell = floor(g);
                float3 local = frac(g) - 0.5;
                float h = Hash31(cell);
                if (h < seuil) return float3(0.0, 0.0, 0.0);

                float3 offset = float3(
                    Hash31(cell + 17.3) - 0.5,
                    Hash31(cell + 41.7) - 0.5,
                    Hash31(cell + 73.1) - 0.5
                ) * 0.58;
                float dist = length(local - offset);
                float rayon = lerp(0.05, 0.14, frac(h * 19.7));
                float pic = smoothstep(rayon, 0.0, dist);
                float scintil = 0.78 + 0.22 * sin(_Time.y * (1.8 + frac(h * 37.0) * 3.5) + h * 60.0);

                float tCol = frac(h * 53.1);
                float3 teinte = tCol < 0.35
                    ? float3(0.72, 0.84, 1.0)
                    : (tCol < 0.72 ? float3(1.0, 0.99, 0.96) : float3(1.0, 0.84, 0.62));
                return teinte * (pic * pic * brillance * scintil);
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(posWS);
                o.dir = normalize(input.positionOS.xyz);
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 d = normalize(input.dir);

                // Fond spatial profond + bande lactée diagonale + étoiles + disque solaire.
                float bande = exp(-pow((d.y * 0.78 + d.x * 0.42 - d.z * 0.46) * 3.4, 2.0));
                float3 fondEspace = float3(0.012, 0.018, 0.042) + float3(0.025, 0.036, 0.072) * bande;
                float3 etoiles = CoucheEtoiles(d, _Densite * 0.62, 0.972, 1.85);
                etoiles += CoucheEtoiles(d + float3(1.7, 2.3, 0.9), _Densite * 1.28, 0.962, 0.85);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float ndl = saturate(dot(d, l));
                float haloSoleil = pow(ndl, 36.0) * 0.45 + pow(ndl, 650.0) * 2.8;
                float3 soleil = float3(1.0, 0.93, 0.76) * haloSoleil;
                float3 espace = fondEspace + etoiles + soleil;

                // Transition douce ciel atmosphérique bleu/crépuscule (près du sol) ↔ espace étoilé (en orbite) !
                float altCam = length(_WorldSpaceCameraPos.xyz) - max(_GfRayonSphere, 1.0);
                float partAtmo = (1.0 - smoothstep(85.0, 320.0, altCam)) * saturate(_GfLumiereJour);

                float3 upCam = normalize(_WorldSpaceCameraPos.xyz + float3(0.0, 0.0001, 0.0));
                float elev = saturate(dot(d, upCam) * 0.75 + 0.25);
                float3 cielAtmo = lerp(_GfHorizonJourCouleur.rgb, _GfCielJourCouleur.rgb, pow(elev, 0.65)) + soleil * 0.55;

                float3 col = lerp(espace, cielAtmo, partAtmo);
                return half4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
