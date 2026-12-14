Shader "Genofauna/Monde3D"
{
    Properties
    {
        _Brillance ("Brillance speculaire", Range(0, 1)) = 0.28
        _Rugosite ("Exposant speculaire", Range(4, 64)) = 22.0
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Geometry"
            "RenderType" = "Opaque"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Back
        ZWrite On
        ZTest LEqual
        Blend Off

        Pass
        {
            Name "Genofauna3D"

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
                float _Brillance;
                float _Rugosite;
            CBUFFER_END

            // Globales pilotées par RenduTerrain3D selon le cycle jour/nuit et le mode sphère.
            float4 _GfSoleilDir;
            float4 _GfSoleilCouleur;
            float4 _GfCielCouleur;
            float4 _GfSolCouleur;
            float4 _GfBrouillardCouleur;
            float _GfBrouillardDensite;
            float _GfModeSphere;
            float _GfRayonSphere;

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;
                // uv.x = facteur émissif [0..1]
                // uv.y = type de matière : 0.0 terrain, 0.25 verrouillé 96, 0.50 végétation, 0.75 créature, 1.0 carapace/oeil
                float2 uv : TEXCOORD0;
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                half4 color : COLOR;
                float2 matParams : TEXCOORD2;
            };

            // Bruit procédural 3D rapide sans couture (parfait sur sphère et relief plat).
            float Hash31(float3 p)
            {
                p = frac(p * float3(0.1031, 0.1030, 0.0973));
                p += dot(p, p.yxz + 33.33);
                return frac((p.x + p.y) * p.z);
            }

            float Noise3(float3 p)
            {
                float3 i = floor(p);
                float3 f = frac(p);
                float3 u = f * f * (3.0 - 2.0 * f);

                float n000 = Hash31(i + float3(0, 0, 0));
                float n100 = Hash31(i + float3(1, 0, 0));
                float n010 = Hash31(i + float3(0, 1, 0));
                float n110 = Hash31(i + float3(1, 1, 0));
                float n001 = Hash31(i + float3(0, 0, 1));
                float n101 = Hash31(i + float3(1, 0, 1));
                float n011 = Hash31(i + float3(0, 1, 1));
                float n111 = Hash31(i + float3(1, 1, 1));

                float nx00 = lerp(n000, n100, u.x);
                float nx10 = lerp(n010, n110, u.x);
                float nx01 = lerp(n001, n101, u.x);
                float nx11 = lerp(n011, n111, u.x);
                float nxy0 = lerp(nx00, nx10, u.y);
                float nxy1 = lerp(nx01, nx11, u.y);
                return lerp(nxy0, nxy1, u.z);
            }

            float Fbm3(float3 p)
            {
                float v = 0.0;
                v += 0.62 * Noise3(p);
                v += 0.38 * Noise3(p * 2.13 + float3(13.7, 7.1, 19.3));
                return v;
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(input.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
                o.color = input.color;
                o.matParams = input.uv;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 n = normalize(input.normalWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 versCam = _WorldSpaceCameraPos.xyz - input.positionWS;
                float dist = length(versCam);
                float3 v = versCam / max(dist, 0.0001);

                bool estSphere = _GfModeSphere > 0.5;
                float3 upPlanete = estSphere ? normalize(input.positionWS) : float3(0.0, 1.0, 0.0);
                float altLoc = estSphere ? (length(input.positionWS) - _GfRayonSphere) : input.positionWS.y;

                float emissif = saturate(input.matParams.x);
                float matId = input.matParams.y;
                float3 albedo = input.color.rgb;

                // Atténuation douce des micro-textures à grande distance (zéro moiré orbital).
                float detailProche = 1.0 / (1.0 + dist * 0.0095);
                float detailMoyen = 1.0 / (1.0 + dist * 0.0018);

                float specMult = _Brillance;
                float specExp = _Rugosite;
                float rimForce = 0.0;
                float sssForce = 0.0;
                float ao = 1.0;

                if (matId < 0.15)
                {
                    // --- TERRAIN ACTIF : textures 3D triplanaires sans couture ---
                    float pente = saturate(1.0 - dot(n, upPlanete));
                    float macro = Fbm3(input.positionWS * 0.045);
                    float grain = Noise3(input.positionWS * 0.58);
                    float micro = Noise3(input.positionWS * 2.10);

                    // Variation naturelle de prairie / sable / terre.
                    float varSol = (macro - 0.5) * 0.16 * detailMoyen + (grain - 0.5) * 0.13 * detailProche + (micro - 0.5) * 0.07 * detailProche;
                    albedo *= (1.0 + varSol);

                    // Strates géologiques sur les pentes raides et falaises.
                    float masqueRoche = smoothstep(0.08, 0.34, pente);
                    float strates = sin(altLoc * 2.6 + macro * 5.0) * 0.5 + 0.5;
                    albedo = lerp(albedo, albedo * lerp(0.76, 1.14, strates), masqueRoche * 0.65 * detailMoyen);

                    // Micro-relief (perturbation de normale 3D projetée dans le plan tangent).
                    float eps = 0.42;
                    float3 pBump = input.positionWS * (0.48 + 0.45 * masqueRoche);
                    float b0 = Noise3(pBump);
                    float3 grad = float3(
                        Noise3(pBump + float3(eps, 0, 0)) - b0,
                        Noise3(pBump + float3(0, eps, 0)) - b0,
                        Noise3(pBump + float3(0, 0, eps)) - b0
                    );
                    grad -= n * dot(grad, n);
                    float forceBump = (0.28 + 0.62 * masqueRoche) * detailProche;
                    n = normalize(n - grad * forceBump);

                    // Scintillement cristallin sur la neige / glace claire.
                    float luma = dot(albedo, float3(0.299, 0.587, 0.114));
                    float masqueNeige = smoothstep(0.62, 0.80, luma) * (1.0 - masqueRoche);
                    float scintil = pow(saturate(micro), 7.0) * masqueNeige * detailProche;
                    specMult = lerp(0.10, 0.42, masqueNeige) + scintil * 0.45;
                    specExp = lerp(14.0, 44.0, masqueNeige);

                    // Occlusion douce dans les pentes et creux rocheux.
                    ao = lerp(1.0, 0.80, masqueRoche) * lerp(0.92, 1.04, macro);
                }
                else if (matId < 0.38)
                {
                    // --- PARCELLES VERROUILLÉES (Planète 96) : relief cartographique soigné ---
                    float macro = Fbm3(input.positionWS * 0.022);
                    albedo *= (0.92 + 0.16 * macro);
                    // Courbes de niveau topographiques discrètes sur les continents verrouillés.
                    if (altLoc > 0.4)
                    {
                        float ligne = 1.0 - smoothstep(0.0, 0.075, abs(frac(altLoc * 0.28) - 0.5));
                        albedo = lerp(albedo, albedo * 1.18 + float3(0.03, 0.05, 0.07), ligne * 0.26 * detailMoyen);
                    }
                    specMult = 0.12;
                    specExp = 16.0;
                }
                else if (matId < 0.62)
                {
                    // --- VÉGÉTATION & DÉCORS : grain naturel + transparence feuillage ---
                    float grainVeg = Noise3(input.positionWS * 1.35);
                    albedo *= (0.90 + 0.20 * grainVeg * detailProche);
                    specMult = 0.14;
                    specExp = 14.0;
                    sssForce = 0.32;
                    rimForce = 0.14;
                }
                else if (matId < 0.88)
                {
                    // --- CRÉATURES VIVANTES : matière organique + rim-light + subsurface ailes ---
                    float grainPeau = Noise3(input.positionWS * 3.4);
                    albedo *= (0.93 + 0.14 * grainPeau * detailProche);
                    specMult = 0.32;
                    specExp = 28.0;
                    rimForce = 0.34;
                    sssForce = 0.26;
                }
                else
                {
                    // --- CARAPACE CHITINEUSE & YEUX BRILLANTS HUMIDES ---
                    specMult = 0.68;
                    specExp = 54.0;
                    rimForce = 0.42;
                }

                // Éclairage directionnel solaire (Lambert adouci sur le vivant, net sur le relief).
                float ndlBrut = dot(n, l);
                float ndl = matId > 0.60
                    ? saturate(ndlBrut * 0.72 + 0.28)
                    : saturate(ndlBrut * 0.88 + 0.12);
                // En mode sphère, atténuation douce côté nuit (terminateur planétaire naturel).
                float jourHemisphere = estSphere ? smoothstep(-0.28, 0.22, dot(upPlanete, l)) : 1.0;
                float3 direct = _GfSoleilCouleur.rgb * (ndl * lerp(0.18, 1.12, jourHemisphere));

                // Ambiante hémisphérique alignée sur la verticale locale de la planète !
                float hemi = saturate(dot(n, upPlanete) * 0.5 + 0.5);
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi) * ao;

                // Reflet spéculaire Blinn-Phong.
                float3 h = normalize(l + v);
                float spec = pow(saturate(dot(n, h)), specExp) * specMult * saturate(ndlBrut) * jourHemisphere;

                // Rim-light (détoure élégamment les silhouettes des créatures et arbres).
                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.0);
                float3 rim = lerp(_GfCielCouleur.rgb, _GfSoleilCouleur.rgb, 0.45) * (fresnel * rimForce * (0.35 + 0.65 * jourHemisphere));

                // Subsurface scattering (ailes, nageoires et feuillages rétro-éclairés par le soleil).
                float backLight = pow(saturate(dot(-v, l)), 2.6) * sssForce * jourHemisphere;
                float3 sss = albedo * _GfSoleilCouleur.rgb * backLight;

                float3 eclaire = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec + rim + sss;

                // Émissif HDR (déclenche un léger Bloom URP sur yeux nocturnes, cris, bordures actives).
                float3 couleurEmissive = albedo * (1.25 + 0.95 * emissif);
                float3 couleur = lerp(eclaire, couleurEmissive, emissif);

                // Brouillard atmosphérique léger pour la profondeur.
                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                couleur = lerp(couleur, _GfBrouillardCouleur.rgb, saturate(fog * 0.82));

                return half4(couleur, 1.0);
            }
            ENDHLSL
        }
    }
}
