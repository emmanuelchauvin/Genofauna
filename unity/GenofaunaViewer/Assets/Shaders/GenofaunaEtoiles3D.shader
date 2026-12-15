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
            float _GfModeSphere;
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

            float Noise2(float2 p)
            {
                float2 i = floor(p);
                float2 f = frac(p);
                float2 u = f * f * (3.0 - 2.0 * f);
                float a = Hash31(float3(i, 1.0));
                float b = Hash31(float3(i + float2(1.0, 0.0), 1.0));
                float c = Hash31(float3(i + float2(0.0, 1.0), 1.0));
                float d = Hash31(float3(i + float2(1.0, 1.0), 1.0));
                return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
            }

            float FbmNuagesCiel(float2 p)
            {
                float v = 0.0;
                float amp = 0.54;
                v += amp * Noise2(p); p = p * 2.08 + float2(7.3, 11.7); amp *= 0.5;
                v += amp * Noise2(p); p = p * 2.04 + float2(-5.1, 4.9); amp *= 0.5;
                v += amp * Noise2(p); p = p * 2.02 + float2(3.7, -8.3); amp *= 0.5;
                v += amp * Noise2(p);
                return v;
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
                float3 dir = normalize(input.positionOS.xyz);
                // Dôme centré sur la caméra à grande distance : zéro parallaxe en mode plat ou sphère !
                float3 posWS = _WorldSpaceCameraPos.xyz + dir * 6800.0;
                o.positionCS = TransformWorldToHClip(posWS);
                o.dir = dir;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 d = normalize(input.dir);
                bool estSphere = _GfModeSphere > 0.5;
                float3 upLoc = estSphere
                    ? normalize(_WorldSpaceCameraPos.xyz + float3(0.0, 0.0001, 0.0))
                    : float3(0.0, 1.0, 0.0);

                // --- 1. Voûte spatiale / nocturne (étoiles + voie lactée) ---
                float bande = exp(-pow((d.y * 0.78 + d.x * 0.42 - d.z * 0.46) * 3.4, 2.0));
                float3 fondEspace = float3(0.012, 0.018, 0.044) + float3(0.026, 0.038, 0.076) * bande;
                float3 etoiles = CoucheEtoiles(d, _Densite * 0.62, 0.972, 1.85);
                etoiles += CoucheEtoiles(d + float3(1.7, 2.3, 0.9), _Densite * 1.28, 0.962, 0.90);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float ndl = saturate(dot(d, l));
                float jour = saturate(_GfLumiereJour);

                // Soleil brillant (le jour / espace) ou Lune argentée (la nuit au sol).
                float disqueAstre = smoothstep(0.9975, 0.9993, ndl);
                float haloSoleil = pow(ndl, 28.0) * 0.48 + pow(ndl, 420.0) * 1.8 + disqueAstre * 2.4;
                float3 colSoleil = float3(1.0, 0.94, 0.78) * haloSoleil;

                // Lune argentée douce la nuit.
                float haloLune = pow(ndl, 48.0) * 0.22 + disqueAstre * 1.45;
                float3 colLune = float3(0.76, 0.86, 1.0) * haloLune;

                float3 astreAtmo = lerp(colLune, colSoleil, smoothstep(0.18, 0.55, jour));
                float3 espace = fondEspace + etoiles + colSoleil;

                // --- 2. Ciel atmosphérique au sol (dégradé bleu/crépuscule + nuages animés le jour + nuit étoilée) ---
                float elev = dot(d, upLoc);
                float elevPos = saturate(elev);
                float3 cielJour = lerp(_GfHorizonJourCouleur.rgb, _GfCielJourCouleur.rgb, pow(elevPos, 0.58));

                // Nuages blancs duveteux animés dans le ciel au-dessus de l'horizon.
                float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                float3 t1 = normalize(cross(refA, upLoc));
                float3 t2 = cross(upLoc, t1);
                float2 uvPlan = float2(dot(d, t1), dot(d, t2)) / max(elevPos + 0.22, 0.22);
                float2 derive = float2(_Time.y * 0.018, _Time.y * 0.007);
                float nCloud = FbmNuagesCiel(uvPlan * 1.35 + derive);
                float masqueNuage = smoothstep(0.50, 0.76, nCloud) * smoothstep(0.02, 0.24, elev) * smoothstep(0.14, 0.45, jour);
                float3 colNuage = lerp(
                    _GfHorizonJourCouleur.rgb * 0.95 + float3(0.12, 0.08, 0.06),
                    float3(0.98, 0.99, 1.0),
                    saturate(jour * 0.85 + 0.15));
                cielJour = lerp(cielJour, colNuage, masqueNuage * 0.78);

                // Mélange fluide nuit étoilée (au sol la nuit) ↔ ciel bleu nuageux (le jour).
                float3 cielNuitSol = fondEspace + etoiles * smoothstep(0.0, 0.18, elev) + colLune * smoothstep(-0.02, 0.08, elev);
                float3 cielAtmo = lerp(cielNuitSol, cielJour + astreAtmo * smoothstep(-0.04, 0.06, elev), smoothstep(0.12, 0.55, jour));

                // En mode plat : toujours ciel atmosphérique ; en mode sphère : fondu progressif vers l'espace en orbite !
                float partAtmo = 1.0;
                if (estSphere)
                {
                    float altCam = length(_WorldSpaceCameraPos.xyz) - max(_GfRayonSphere, 1.0);
                    partAtmo = 1.0 - smoothstep(85.0, 320.0, altCam);
                }

                float3 col = lerp(espace, cielAtmo, partAtmo);
                return half4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
