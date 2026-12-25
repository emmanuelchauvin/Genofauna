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
            float _GfTexturesActives;

            // Textures PBR 1024×1024 sans couture (herbe, sable, roche fracturée, neige) + normal maps.
            TEXTURE2D(_TexHerbe);  SAMPLER(sampler_TexHerbe);
            TEXTURE2D(_NormHerbe); SAMPLER(sampler_NormHerbe);
            TEXTURE2D(_TexSable);  SAMPLER(sampler_TexSable);
            TEXTURE2D(_NormSable); SAMPLER(sampler_NormSable);
            TEXTURE2D(_TexRoche);  SAMPLER(sampler_TexRoche);
            TEXTURE2D(_NormRoche); SAMPLER(sampler_NormRoche);
            TEXTURE2D(_TexNeige);  SAMPLER(sampler_TexNeige);
            TEXTURE2D(_NormNeige); SAMPLER(sampler_NormNeige);

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;
                // uv.x = facteur émissif [0..1]
                // uv.y = type de matière : 0.0 terrain, 0.25 verrouillé 96, 0.50 végétation (vent), 0.75 créature, 1.0 carapace/oeil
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
                return 0.60 * Noise3(p) + 0.28 * Noise3(p * 2.13 + float3(13.7, 7.1, 19.3))
                    + 0.12 * Noise3(p * 4.41 + float3(5.3, 23.1, 11.7));
            }

            // Gradient analytique rapide pour micro-normales organiques (peau, écailles, feuilles).
            float3 MicroNormalBump(float3 p, float echelle, float force)
            {
                float3 q = p * echelle;
                float eps = 0.08;
                float c = Noise3(q);
                float dx = Noise3(q + float3(eps, 0.0, 0.0)) - c;
                float dy = Noise3(q + float3(0.0, eps, 0.0)) - c;
                float dz = Noise3(q + float3(0.0, 0.0, eps)) - c;
                return float3(dx, dy, dz) * (force / eps);
            }

            // Échantillonnage triplanaire albedo + normal map en espace monde (zéro couture UV sur la sphère !).
            void SampleTriplanar(
                TEXTURE2D_PARAM(texAlb, smpAlb),
                TEXTURE2D_PARAM(texNorm, smpNorm),
                float3 posWS, float3 nWS, float3 wTri, float echelle, float forceNorm,
                out float3 outAlb, out float3 outNormDelta)
            {
                float2 uvX = posWS.zy * echelle;
                float2 uvY = posWS.xz * echelle;
                float2 uvZ = posWS.xy * echelle;

                // Double échelle rotative discrète pour casser toute répétition sur les grandes plaines.
                float2 uvY2 = float2(uvY.x * 0.80 - uvY.y * 0.60, uvY.x * 0.60 + uvY.y * 0.80) * 0.29;

                float3 aX = SAMPLE_TEXTURE2D(texAlb, smpAlb, uvX).rgb;
                float3 aY = lerp(SAMPLE_TEXTURE2D(texAlb, smpAlb, uvY).rgb, SAMPLE_TEXTURE2D(texAlb, smpAlb, uvY2).rgb, 0.28);
                float3 aZ = SAMPLE_TEXTURE2D(texAlb, smpAlb, uvZ).rgb;
                outAlb = aX * wTri.x + aY * wTri.y + aZ * wTri.z;

                float2 nX = (SAMPLE_TEXTURE2D(texNorm, smpNorm, uvX).rg * 2.0 - 1.0) * forceNorm;
                float2 nY = (SAMPLE_TEXTURE2D(texNorm, smpNorm, uvY).rg * 2.0 - 1.0) * forceNorm;
                float2 nZ = (SAMPLE_TEXTURE2D(texNorm, smpNorm, uvZ).rg * 2.0 - 1.0) * forceNorm;

                // Projection des perturbations tangentes dans l'espace monde.
                float3 dX = float3(0.0, nX.y, nX.x);
                float3 dY = float3(nY.x, 0.0, nY.y);
                float3 dZ = float3(nZ.x, nZ.y, 0.0);
                outNormDelta = dX * wTri.x + dY * wTri.y + dZ * wTri.z;
            }

            // Courbe filmique douce (type ACES léger) : préserve saturation, ombres profondes et éclats dorés.
            float3 ToneMapFilmic(float3 x)
            {
                float3 a = x * (2.51 * x + 0.03);
                float3 b = x * (2.43 * x + 0.59) + 0.14;
                return saturate(a / max(b, 0.0001));
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);

                // Vent organique temps réel sur toute la végétation (arbres, palmes, fougères, herbes).
                if (input.uv.y > 0.40 && input.uv.y < 0.62)
                {
                    float3 upLoc = (_GfModeSphere > 0.5) ? normalize(posWS) : float3(0.0, 1.0, 0.0);
                    float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                    float3 ventDir1 = normalize(cross(refA, upLoc));
                    float3 ventDir2 = cross(upLoc, ventDir1);

                    // Vagues de vent amples et fluides sur les hautes herbes, palmes et cimes d'arbres.
                    float facteurSouplesse = saturate(dot(nWS, upLoc) * 0.55 + 0.42);
                    float phase1 = _Time.y * 1.75 + dot(posWS, float3(0.14, 0.08, 0.18));
                    float phase2 = _Time.y * 3.35 + dot(posWS, float3(0.42, 0.25, -0.34));
                    float rafale = sin(phase1) * 0.68 + sin(phase2) * 0.32;
                    float lat = cos(phase1 * 0.82 + 1.1) * 0.45;
                    posWS += (ventDir1 * rafale + ventDir2 * lat) * (0.16 * facteurSouplesse);
                }

                o.positionWS = posWS;
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = nWS;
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

                float detailProche = 1.0 / (1.0 + dist * 0.0065);
                float detailMoyen = 1.0 / (1.0 + dist * 0.0012);

                float specMult = _Brillance;
                float specExp = _Rugosite;
                float rimForce = 0.0;
                float sssForce = 0.0;
                float ao = 1.0;

                if (matId < 0.15)
                {
                    // --- TERRAIN ACTIF : TEXTURES PBR 1024×1024 TRIPLANAIRES + NORMAL MAPS + BERGE HUMIDE ---
                    float pente = saturate(1.0 - dot(n, upPlanete));
                    float macro = Fbm3(input.positionWS * 0.036);

                    float luma = dot(albedo, float3(0.299, 0.587, 0.114));
                    float rougeMoinsVert = albedo.r - albedo.g;
                    float bleuPlus = albedo.b - 0.5 * (albedo.r + albedo.g);

                    float pRoche = smoothstep(0.08, 0.28, pente);
                    float pNeige = smoothstep(0.56, 0.74, luma) * smoothstep(-0.04, 0.06, bleuPlus + 0.04) * (1.0 - pRoche * 0.85);
                    float pSable = smoothstep(0.02, 0.16, rougeMoinsVert) * (1.0 - pRoche) * (1.0 - pNeige);
                    float pHerbe = saturate(1.0 - pRoche - pNeige - pSable);
                    float somP = max(pRoche + pNeige + pSable + pHerbe, 0.0001);
                    pRoche /= somP; pNeige /= somP; pSable /= somP; pHerbe /= somP;

                    if (_GfTexturesActives > 0.5)
                    {
                        float3 wTri = pow(abs(n), 4.0);
                        wTri /= max(wTri.x + wTri.y + wTri.z, 0.0001);

                        float3 albH, nH, albS, nS, albR, nR, albN, nN;
                        SampleTriplanar(TEXTURE2D_ARGS(_TexHerbe, sampler_TexHerbe), TEXTURE2D_ARGS(_NormHerbe, sampler_NormHerbe),
                            input.positionWS, n, wTri, 0.085, 0.72 * detailProche + 0.16, albH, nH);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexSable, sampler_TexSable), TEXTURE2D_ARGS(_NormSable, sampler_NormSable),
                            input.positionWS, n, wTri, 0.070, 0.66 * detailProche + 0.16, albS, nS);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexRoche, sampler_TexRoche), TEXTURE2D_ARGS(_NormRoche, sampler_NormRoche),
                            input.positionWS, n, wTri, 0.052, 0.96 * detailProche + 0.30, albR, nR);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexNeige, sampler_TexNeige), TEXTURE2D_ARGS(_NormNeige, sampler_NormNeige),
                            input.positionWS, n, wTri, 0.062, 0.50 * detailProche + 0.14, albN, nN);

                        float3 texAlb = albH * pHerbe + albS * pSable + albR * pRoche + albN * pNeige;
                        float3 deltaN = nH * pHerbe + nS * pSable + nR * pRoche + nN * pNeige;

                        float3 detailAlb = lerp(float3(1.0, 1.0, 1.0), texAlb * 1.07, 0.84 * detailMoyen + 0.16);
                        albedo *= detailAlb * lerp(0.89, 1.11, macro);

                        deltaN -= n * dot(deltaN, n);
                        n = normalize(n + deltaN);

                        float texLum = dot(texAlb, float3(0.3, 0.6, 0.1));
                        ao = lerp(0.72, 1.07, saturate(texLum)) * lerp(1.0, 0.80, pRoche);
                    }
                    else
                    {
                        float grain = Noise3(input.positionWS * 0.75);
                        albedo *= (0.92 + 0.16 * grain * detailProche);
                        ao = lerp(1.0, 0.82, pRoche);
                    }

                    // Zone de berge humide près du niveau d'eau : sable/roche foncé et brillant.
                    float humide = (1.0 - smoothstep(-0.15, 1.25, altLoc)) * smoothstep(-2.5, -0.1, altLoc);
                    albedo *= lerp(1.0, 0.74, humide * 0.78);

                    float microSpark = Hash31(floor(input.positionWS * 6.5));
                    float eclatNeige = pow(saturate(microSpark), 9.0) * pNeige * detailProche;
                    specMult = pHerbe * 0.10 + pSable * 0.18 + pRoche * 0.24 + pNeige * 0.44 + eclatNeige * 0.72 + humide * 0.36;
                    specExp = lerp(pHerbe * 14.0 + pSable * 22.0 + pRoche * 28.0 + pNeige * 52.0, 64.0, humide);
                }
                else if (matId < 0.38)
                {
                    // --- PARCELLES VERROUILLÉES (Planète 96) : relief cartographique soigné ---
                    float macro = Fbm3(input.positionWS * 0.022);
                    albedo *= (0.92 + 0.16 * macro);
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
                    // --- VÉGÉTATION & ARBRES : nervures fines + subsurface chlorophylle chaud ---
                    float grainVeg = Fbm3(input.positionWS * 1.45);
                    albedo *= (0.86 + 0.28 * grainVeg * detailProche);
                    float3 bumpVeg = MicroNormalBump(input.positionWS, 2.2, 0.22 * detailProche);
                    bumpVeg -= n * dot(bumpVeg, n);
                    n = normalize(n + bumpVeg);
                    // Occlusion douce sous les houppiers (feuilles du dessous plus sombres).
                    ao = lerp(0.76, 1.06, saturate(dot(n, upPlanete) * 0.5 + 0.5));
                    specMult = 0.18;
                    specExp = 18.0;
                    sssForce = 0.46;
                    rimForce = 0.20;
                }
                else if (matId < 0.88)
                {
                    // --- CRÉATURES VIVANTES : micro-texture peau/pelage/écailles + rim velouté ---
                    float grainPeau = Fbm3(input.positionWS * 3.8);
                    albedo *= (0.90 + 0.20 * grainPeau * detailProche);
                    float3 bumpPeau = MicroNormalBump(input.positionWS, 5.2, 0.20 * detailProche);
                    bumpPeau -= n * dot(bumpPeau, n);
                    n = normalize(n + bumpPeau);
                    // Ombrage ventral naturel pour un volume organique très lisible.
                    ao = lerp(0.78, 1.05, saturate(dot(n, upPlanete) * 0.5 + 0.5));
                    specMult = 0.36;
                    specExp = 32.0;
                    rimForce = 0.42;
                    sssForce = 0.32;
                }
                else
                {
                    // --- CARAPACE CHITINEUSE & YEUX HUMIDES BRILLANTS ---
                    float3 bumpChit = MicroNormalBump(input.positionWS, 6.5, 0.12 * detailProche);
                    bumpChit -= n * dot(bumpChit, n);
                    n = normalize(n + bumpChit);
                    specMult = 0.82;
                    specExp = 68.0;
                    rimForce = 0.52;
                }

                // Éclairage directionnel solaire (enveloppant & translucide sur la végétation pour éviter les brins noirs).
                float ndlBrut = dot(n, l);
                bool estVeg = (matId > 0.38 && matId < 0.62);
                float ndl = estVeg
                    ? saturate(abs(ndlBrut) * 0.52 + 0.48)
                    : (matId > 0.60
                        ? saturate(ndlBrut * 0.72 + 0.28)
                        : saturate(ndlBrut * 0.90 + 0.10));
                float jourHemisphere = estSphere ? smoothstep(-0.28, 0.22, dot(upPlanete, l)) : 1.0;
                float3 direct = _GfSoleilCouleur.rgb * (ndl * lerp(0.24, 1.24, jourHemisphere));

                // Ambiante hémisphérique alignée sur la verticale locale de la planète.
                float hemi = estVeg
                    ? saturate(dot(n, upPlanete) * 0.35 + 0.65)
                    : saturate(dot(n, upPlanete) * 0.5 + 0.5);
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi) * (ao * (estVeg ? 1.22 : 1.08));

                float3 h = normalize(l + v);
                float spec = pow(saturate(dot(n, h)), specExp) * specMult * saturate(ndlBrut) * jourHemisphere;

                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.0);
                float3 rim = lerp(_GfCielCouleur.rgb, _GfSoleilCouleur.rgb, 0.52) * (fresnel * rimForce * (0.35 + 0.65 * jourHemisphere));

                float backLight = pow(saturate(dot(-v, l)), 2.4) * sssForce * jourHemisphere;
                float3 sssTeinte = (matId > 0.38 && matId < 0.62)
                    ? (albedo * float3(1.15, 1.25, 0.75))
                    : albedo;
                float3 sss = sssTeinte * _GfSoleilCouleur.rgb * backLight;

                float3 eclaire = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec + rim + sss;
                eclaire = lerp(eclaire, ToneMapFilmic(eclaire * 1.18), 0.72);

                float3 couleurEmissive = albedo * (1.28 + 0.95 * emissif);
                float3 couleur = lerp(eclaire, couleurEmissive, emissif);

                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                couleur = lerp(couleur, _GfBrouillardCouleur.rgb, saturate(fog * 0.80));

                return half4(couleur, 1.0);
            }
            ENDHLSL
        }
    }
}
