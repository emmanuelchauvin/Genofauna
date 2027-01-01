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
            "Queue" = "Background"
            "RenderType" = "Opaque"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Front
        ZWrite Off
        ZTest LEqual
        Blend Off

        Pass
        {
            Name "UniversalForward"
            Tags { "LightMode" = "UniversalForward" }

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
                float scintil = 0.80 + 0.20 * sin(_Time.y * (1.6 + frac(h * 37.0) * 3.2) + h * 60.0);

                float tCol = frac(h * 53.1);
                float3 teinte = tCol < 0.35
                    ? float3(0.72, 0.84, 1.0)
                    : (tCol < 0.72 ? float3(1.0, 0.98, 0.94) : float3(1.0, 0.84, 0.62));
                return teinte * (pic * pic * brillance * scintil);
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                float3 dir = normalize(input.positionOS.xyz);
                // Rayon 4200 u strictement inférieur à farClipPlane (9500 u) : jamais clippé.
                float3 posWS = _WorldSpaceCameraPos.xyz + dir * 4200.0;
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

                // --- 1. Voûte spatiale / nocturne (étoiles + fine voie lactée) ---
                float bande = exp(-pow((d.y * 0.78 + d.x * 0.42 - d.z * 0.46) * 3.6, 2.0));
                float3 fondEspace = float3(0.010, 0.016, 0.038) + float3(0.022, 0.034, 0.068) * bande;
                float3 etoiles = CoucheEtoiles(d, _Densite * 0.62, 0.972, 1.75);
                etoiles += CoucheEtoiles(d + float3(1.7, 2.3, 0.9), _Densite * 1.28, 0.962, 0.85);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float ndl = saturate(dot(d, l));
                float jour = saturate(_GfLumiereJour);
                float crepuscule = exp(-pow((jour - 0.30) / 0.24, 2.0));

                // Soleil HDR (jour) et lune argentée (nuit).
                float disqueAstre = smoothstep(0.9976, 0.9994, ndl);
                float haloSoleil = pow(ndl, 22.0) * 0.42 + pow(ndl, 360.0) * 1.65 + disqueAstre * 2.2;
                float3 colSoleil = lerp(float3(1.0, 0.64, 0.34), float3(1.0, 0.94, 0.80), smoothstep(0.18, 0.65, jour)) * haloSoleil;

                float haloLune = pow(ndl, 52.0) * 0.20 + disqueAstre * 1.35;
                float3 colLune = float3(0.76, 0.86, 1.0) * haloLune;

                float3 astreAtmo = lerp(colLune, colSoleil, smoothstep(0.18, 0.55, jour));
                float3 espace = fondEspace + etoiles + colSoleil;

                // --- 2. Ciel atmosphérique Rayleigh + Mie naturaliste ---
                float elev = dot(d, upLoc);
                float elevPos = saturate(elev);
                float3 cielBase = lerp(_GfHorizonJourCouleur.rgb, _GfCielJourCouleur.rgb, pow(elevPos, 0.52));

                // Diffusion Mie dorée vers le soleil, renforcée à l'aube et au crépuscule.
                float mieHorizon = pow(ndl, 4.5) * exp(-abs(elev) * 2.8);
                float3 teinteMie = lerp(float3(1.0, 0.82, 0.56), float3(1.0, 0.48, 0.22), crepuscule);
                cielBase += teinteMie * (mieHorizon * lerp(0.18, 0.72, crepuscule) * smoothstep(0.05, 0.45, jour));

                // Double couche nuageuse (cumulus bas + fins cirrus d'altitude).
                float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                float3 t1 = normalize(cross(refA, upLoc));
                float3 t2 = cross(upLoc, t1);
                float2 uvPlan = float2(dot(d, t1), dot(d, t2)) / max(elevPos + 0.20, 0.20);
                float masqueElev = smoothstep(0.02, 0.22, elev);

                float nCumulus = FbmNuagesCiel(uvPlan * 1.25 + float2(_Time.y * 0.015, _Time.y * 0.006));
                float mCumulus = smoothstep(0.50, 0.77, nCumulus) * masqueElev;
                float nCirrus = FbmNuagesCiel(uvPlan * 2.6 + float2(-_Time.y * 0.009, _Time.y * 0.011));
                float mCirrus = smoothstep(0.58, 0.84, nCirrus) * masqueElev * 0.42;

                float rimNuage = pow(ndl, 3.0);
                float3 cNuageJour = lerp(float3(0.84, 0.88, 0.94), float3(1.0, 0.98, 0.92), 0.5 + 0.5 * rimNuage);
                float3 cNuageCrep = lerp(float3(0.46, 0.30, 0.36), float3(1.0, 0.62, 0.36), 0.4 + 0.6 * rimNuage);
                float3 cNuageNuit = float3(0.06, 0.09, 0.16) + float3(0.14, 0.19, 0.28) * rimNuage;
                float3 colNuage = lerp(cNuageNuit, cNuageJour, smoothstep(0.10, 0.62, jour));
                colNuage = lerp(colNuage, cNuageCrep, crepuscule * 0.68);

                float alphaNuages = saturate(mCumulus * 0.72 + mCirrus * 0.55) * smoothstep(0.06, 0.36, jour + 0.14);
                float3 cielJour = lerp(cielBase, colNuage, alphaNuages);

                // Nuit lunaire naturelle : horizon légèrement plus lumineux que le zénith.
                float3 cielNuitSol = fondEspace
                    + lerp(float3(0.036, 0.056, 0.105), float3(0.0, 0.0, 0.0), pow(elevPos, 0.6))
                    + etoiles * smoothstep(0.02, 0.20, elev) * (1.0 - alphaNuages * 0.85)
                    + colLune * smoothstep(-0.02, 0.08, elev);
                cielNuitSol = lerp(cielNuitSol, cNuageNuit, mCumulus * 0.32);

                float3 cielAtmo = lerp(cielNuitSol, cielJour + astreAtmo * smoothstep(-0.04, 0.06, elev), smoothstep(0.12, 0.55, jour));

                // En mode plat : ciel atmosphérique ; en mode sphère : fondu doux vers l'espace en orbite.
                float partAtmo = 1.0;
                if (estSphere)
                {
                    float altCam = length(_WorldSpaceCameraPos.xyz) - max(_GfRayonSphere, 1.0);
                    partAtmo = 1.0 - smoothstep(90.0, 280.0, altCam);
                }

                float3 col = lerp(espace, cielAtmo, partAtmo);
                return half4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
