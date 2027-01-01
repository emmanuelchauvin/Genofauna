Shader "Genofauna/Monde3D"
{
    Properties
    {
        _Brillance ("Brillance speculaire", Range(0, 1)) = 0.28
        _Rugosite ("Exposant speculaire", Range(4, 64)) = 22.0
        _CouleurInstance ("Teinte instance", Color) = (1, 1, 1, 1)
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Geometry"
            "RenderType" = "Opaque"
            "RenderPipeline" = "UniversalPipeline"
        }

        HLSLINCLUDE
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
        float _GfOmbresForce;

        // Déformation organique de vent partagée entre toutes les passes (rendu, ombres, profondeur, SSAO).
        // matParams.y ∈ (0.42 ; 0.48) : flore instanciée ancrée à la racine (poids de vent dans matParams.x).
        // matParams.y ∈ [0.48 ; 0.62) : ancienne/granule végétation.
        float3 AppliquerVentVegetalWS(float3 posWS, float3 nWS, float2 matParams)
        {
            float matId = matParams.y;
            if (matId > 0.42 && matId < 0.48)
            {
                float poidsHauteur = saturate(matParams.x);
                if (poidsHauteur > 0.001)
                {
                    float3 upLoc = (_GfModeSphere > 0.5) ? normalize(posWS) : float3(0.0, 1.0, 0.0);
                    float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                    float3 ventDir1 = normalize(cross(refA, upLoc));
                    float3 ventDir2 = cross(upLoc, ventDir1);

                    float souplesse = poidsHauteur * poidsHauteur;
                    float phase1 = _Time.y * 1.45 + dot(posWS, float3(0.11, 0.06, 0.14));
                    float phase2 = _Time.y * 3.10 + dot(posWS, float3(0.38, 0.22, -0.31));
                    float phase3 = _Time.y * 5.20 + dot(posWS, float3(-0.62, 0.41, 0.47));
                    float rafale = sin(phase1) * 0.64 + sin(phase2) * 0.28 + sin(phase3) * 0.08;
                    float lat = cos(phase1 * 0.82 + 1.05) * 0.36 + sin(phase2 * 0.95) * 0.14;
                    posWS += (ventDir1 * rafale + ventDir2 * lat) * (0.28 * souplesse);
                }
            }
            else if (matId >= 0.48 && matId < 0.62)
            {
                float3 upLoc = (_GfModeSphere > 0.5) ? normalize(posWS) : float3(0.0, 1.0, 0.0);
                float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                float3 ventDir1 = normalize(cross(refA, upLoc));
                float3 ventDir2 = cross(upLoc, ventDir1);

                float facteurSouplesse = saturate(dot(nWS, upLoc) * 0.55 + 0.42);
                float phase1 = _Time.y * 1.65 + dot(posWS, float3(0.14, 0.08, 0.18));
                float phase2 = _Time.y * 3.15 + dot(posWS, float3(0.42, 0.25, -0.34));
                float rafale = sin(phase1) * 0.66 + sin(phase2) * 0.34;
                float lat = cos(phase1 * 0.80 + 1.1) * 0.42;
                posWS += (ventDir1 * rafale + ventDir2 * lat) * (0.14 * facteurSouplesse);
            }
            return posWS;
        }
        ENDHLSL

        Pass
        {
            Name "UniversalForward"
            Tags { "LightMode" = "UniversalForward" }

            Cull Back
            ZWrite On
            ZTest LEqual
            Blend Off

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #pragma multi_compile_instancing
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile_fragment _ _SCREEN_SPACE_OCCLUSION

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"

            UNITY_INSTANCING_BUFFER_START(Props)
                UNITY_DEFINE_INSTANCED_PROP(float4, _CouleurInstance)
            UNITY_INSTANCING_BUFFER_END(Props)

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
                // uv.x = facteur émissif [0..1] (ou poids de vent [0..1] pour flore instanciée matId=0.45)
                // uv.y = type de matière : 0.0 terrain, 0.25 parcelles 96, 0.45 flore instanciée, 0.50 végétation/granules, 0.75 créature, 1.0 carapace/oeil
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                half4 color : COLOR;
                float2 matParams : TEXCOORD2;
                UNITY_VERTEX_INPUT_INSTANCE_ID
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

            // Échantillonnage triplanaire albedo + normal map en espace monde (zéro couture UV sur la sphère).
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

                float3 dX = float3(0.0, nX.y, nX.x);
                float3 dY = float3(nY.x, 0.0, nY.y);
                float3 dZ = float3(nZ.x, nZ.y, 0.0);
                outNormDelta = dX * wTri.x + dY * wTri.y + dZ * wTri.z;
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentVegetalWS(posWS, nWS, input.uv);

                o.positionWS = posWS;
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = nWS;
                o.color = input.color;
                o.matParams = input.uv;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(input);
                float3 n = normalize(input.normalWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 versCam = _WorldSpaceCameraPos.xyz - input.positionWS;
                float dist = length(versCam);
                float3 v = versCam / max(dist, 0.0001);

                bool estSphere = _GfModeSphere > 0.5;
                float3 upPlanete = estSphere ? normalize(input.positionWS) : float3(0.0, 1.0, 0.0);
                float altLoc = estSphere ? (length(input.positionWS) - _GfRayonSphere) : input.positionWS.y;

                float matId = input.matParams.y;
                float emissif = (matId > 0.42 && matId < 0.48) ? 0.0 : saturate(input.matParams.x);
                float3 albedo = input.color.rgb;
                #ifdef UNITY_INSTANCING_ENABLED
                    half4 teinteInst = UNITY_ACCESS_INSTANCED_PROP(Props, _CouleurInstance);
                    if (teinteInst.a > 0.001h) albedo *= teinteInst.rgb;
                #endif

                float detailProche = 1.0 / (1.0 + dist * 0.0065);
                float detailMoyen = 1.0 / (1.0 + dist * 0.0012);

                float specMult = _Brillance;
                float specExp = _Rugosite;
                float rimForce = 0.0;
                float sssForce = 0.0;
                float ao = 1.0;

                if (matId < 0.15)
                {
                    // --- TERRAIN ACTIF : MÉLANGE TRIPLANAIRE ORGANIQUE PAR PENTE, ALTITUDE & HUMIDITÉ ---
                    float pente = saturate(1.0 - dot(n, upPlanete));
                    float macro = Fbm3(input.positionWS * 0.022);
                    float macroFin = Fbm3(input.positionWS * 0.085);
                    float macroWarp = (macro - 0.5) * 0.09 + (macroFin - 0.5) * 0.05;

                    float bergeHumide = (input.color.a < 0.999)
                        ? saturate(1.0 - input.color.a)
                        : ((1.0 - smoothstep(-0.15, 1.35, altLoc)) * smoothstep(-2.8, -0.1, altLoc));

                    float luma = dot(albedo, float3(0.299, 0.587, 0.114));
                    float rougeMoinsVert = albedo.r - albedo.g;
                    float bleuPlus = albedo.b - 0.5 * (albedo.r + albedo.g);

                    // Seuil de roche relevé pour que les berges douces restent sable/galets/limon.
                    float pRoche = smoothstep(0.14, 0.36, pente + macroWarp * 0.5);
                    float pNeige = smoothstep(0.56, 0.74, luma + macroWarp * 0.4) * smoothstep(-0.04, 0.06, bleuPlus + 0.04) * (1.0 - pRoche * 0.85);
                    float pSableBase = smoothstep(0.02, 0.16, rougeMoinsVert + macroWarp * 0.35);
                    float pSable = saturate(max(pSableBase, bergeHumide * 0.78)) * (1.0 - pRoche) * (1.0 - pNeige);
                    float pHerbe = saturate(1.0 - pRoche - pNeige - pSable);
                    float somP = max(pRoche + pNeige + pSable + pHerbe, 0.0001);
                    pRoche /= somP; pNeige /= somP; pSable /= somP; pHerbe /= somP;

                    if (_GfTexturesActives > 0.5)
                    {
                        float3 wTri = pow(abs(n), 4.0);
                        wTri /= max(wTri.x + wTri.y + wTri.z, 0.0001);

                        float3 albH, nH, albS, nS, albR, nR, albN, nN;
                        SampleTriplanar(TEXTURE2D_ARGS(_TexHerbe, sampler_TexHerbe), TEXTURE2D_ARGS(_NormHerbe, sampler_NormHerbe),
                            input.positionWS, n, wTri, 0.082, 0.58 * detailProche + 0.12, albH, nH);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexSable, sampler_TexSable), TEXTURE2D_ARGS(_NormSable, sampler_NormSable),
                            input.positionWS, n, wTri, 0.068, 0.54 * detailProche + 0.12, albS, nS);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexRoche, sampler_TexRoche), TEXTURE2D_ARGS(_NormRoche, sampler_NormRoche),
                            input.positionWS, n, wTri, 0.048, 0.62 * detailProche + 0.18, albR, nR);
                        SampleTriplanar(TEXTURE2D_ARGS(_TexNeige, sampler_TexNeige), TEXTURE2D_ARGS(_NormNeige, sampler_NormNeige),
                            input.positionWS, n, wTri, 0.060, 0.38 * detailProche + 0.10, albN, nN);

                        float3 texAlb = albH * pHerbe + albS * pSable + albR * pRoche + albN * pNeige;
                        float3 deltaN = nH * pHerbe + nS * pSable + nR * pRoche + nN * pNeige;

                        float3 detailAlb = lerp(float3(1.0, 1.0, 1.0), texAlb * 1.02, 0.74 * detailMoyen + 0.16);
                        float varMacro = lerp(0.91, 1.09, macro) * lerp(0.95, 1.05, macroFin);
                        albedo *= detailAlb * varMacro;

                        deltaN -= n * dot(deltaN, n);
                        n = normalize(n + deltaN);

                        float texLum = dot(texAlb, float3(0.3, 0.6, 0.1));
                        ao = lerp(0.88, 1.03, saturate(texLum)) * lerp(1.0, 0.92, pRoche);
                    }
                    else
                    {
                        float grain = Noise3(input.positionWS * 0.75);
                        albedo *= (0.93 + 0.14 * grain * detailProche);
                        ao = lerp(1.0, 0.92, pRoche);
                    }

                    // Berge galets/boue humide : assombrissement progressif et spéculaire humide naturel.
                    albedo *= lerp(1.0, 0.72, bergeHumide * 0.70);

                    float microSpark = Hash31(floor(input.positionWS * 6.5));
                    float eclatNeige = pow(saturate(microSpark), 11.0) * pNeige * detailProche;
                    specMult = pHerbe * 0.07 + pSable * 0.15 + pRoche * 0.20 + pNeige * 0.36 + eclatNeige * 0.40 + bergeHumide * 0.38;
                    specExp = lerp(pHerbe * 14.0 + pSable * 20.0 + pRoche * 24.0 + pNeige * 44.0, 62.0, bergeHumide);
                }
                else if (matId < 0.38)
                {
                    // --- PARCELLES VOISINES (Planète 96) : continuité triplanaire naturelle ---
                    float pente = saturate(1.0 - dot(n, upPlanete));
                    float macro = Fbm3(input.positionWS * 0.018);
                    float macroFin = Fbm3(input.positionWS * 0.065);
                    float bergeHumide = saturate(1.0 - input.color.a);

                    float pRoche = smoothstep(0.14, 0.38, pente + (macro - 0.5) * 0.08);
                    float luma = dot(albedo, float3(0.299, 0.587, 0.114));
                    float pNeige = smoothstep(0.58, 0.78, luma + smoothstep(8.0, 16.0, altLoc) * 0.35) * (1.0 - pRoche * 0.8);
                    float pSable = saturate(bergeHumide * 0.85 + (albedo.r - albedo.g) * 1.4) * (1.0 - pRoche) * (1.0 - pNeige);
                    float pHerbe = saturate(1.0 - pRoche - pNeige - pSable);
                    float somP = max(pRoche + pNeige + pSable + pHerbe, 0.0001);
                    pRoche /= somP; pNeige /= somP; pSable /= somP; pHerbe /= somP;

                    if (_GfTexturesActives > 0.5 && altLoc > -0.5)
                    {
                        float3 wTri = pow(abs(n), 4.0);
                        wTri /= max(wTri.x + wTri.y + wTri.z, 0.0001);
                        float2 uvY = input.positionWS.xz * 0.055;
                        float3 aH = SAMPLE_TEXTURE2D(_TexHerbe, sampler_TexHerbe, uvY).rgb;
                        float3 aS = SAMPLE_TEXTURE2D(_TexSable, sampler_TexSable, input.positionWS.xz * 0.048).rgb;
                        float3 aR = SAMPLE_TEXTURE2D(_TexRoche, sampler_TexRoche, input.positionWS.xy * 0.040).rgb * (wTri.x + wTri.z)
                                  + SAMPLE_TEXTURE2D(_TexRoche, sampler_TexRoche, input.positionWS.xz * 0.040).rgb * wTri.y;
                        float3 aN = SAMPLE_TEXTURE2D(_TexNeige, sampler_TexNeige, uvY).rgb;
                        float3 texAlb = aH * pHerbe + aS * pSable + aR * pRoche + aN * pNeige;
                        albedo *= lerp(float3(1.0, 1.0, 1.0), texAlb * 1.02, 0.62 * detailMoyen + 0.14);
                    }

                    albedo *= lerp(0.91, 1.09, macro) * lerp(0.96, 1.04, macroFin);
                    albedo *= lerp(1.0, 0.78, bergeHumide * 0.62);
                    specMult = pHerbe * 0.08 + pSable * 0.14 + pRoche * 0.18 + pNeige * 0.30 + bergeHumide * 0.28;
                    specExp = lerp(18.0, 50.0, bergeHumide);
                }
                else if (matId < 0.62)
                {
                    // --- VÉGÉTATION & ARBRES : nervures fines + subsurface chlorophylle chaud ---
                    float grainVeg = Fbm3(input.positionWS * 1.45);
                    albedo *= (0.88 + 0.24 * grainVeg * detailProche);
                    float3 bumpVeg = MicroNormalBump(input.positionWS, 2.2, 0.20 * detailProche);
                    bumpVeg -= n * dot(bumpVeg, n);
                    n = normalize(n + bumpVeg);
                    ao = lerp(0.80, 1.04, saturate(dot(n, upPlanete) * 0.5 + 0.5));
                    specMult = 0.16;
                    specExp = 18.0;
                    sssForce = 0.42;
                    rimForce = 0.18;
                }
                else if (matId < 0.88)
                {
                    // --- CRÉATURES VIVANTES : micro-texture peau/pelage/écailles + rim velouté ---
                    float grainPeau = Fbm3(input.positionWS * 3.8);
                    albedo *= (0.90 + 0.20 * grainPeau * detailProche);
                    float3 bumpPeau = MicroNormalBump(input.positionWS, 5.2, 0.18 * detailProche);
                    bumpPeau -= n * dot(bumpPeau, n);
                    n = normalize(n + bumpPeau);
                    ao = lerp(0.80, 1.04, saturate(dot(n, upPlanete) * 0.5 + 0.5));
                    specMult = 0.34;
                    specExp = 32.0;
                    rimForce = 0.36;
                    sssForce = 0.28;
                }
                else
                {
                    // --- CARAPACE CHITINEUSE & YEUX HUMIDES BRILLANTS ---
                    float3 bumpChit = MicroNormalBump(input.positionWS, 6.5, 0.12 * detailProche);
                    bumpChit -= n * dot(bumpChit, n);
                    n = normalize(n + bumpChit);
                    specMult = 0.78;
                    specExp = 68.0;
                    rimForce = 0.46;
                }

                // Ombres cascadées temps réel URP 17.7.0 + SSAO screen-space.
                float4 shadowCoord = TransformWorldToShadowCoord(input.positionWS, false);
                float attenOmbre = lerp(1.0, (float)SampleMainLightRealtimeShadow(shadowCoord, false), saturate(_GfOmbresForce));
                float2 screenUV = GetNormalizedScreenSpaceUV(input.positionCS);
                AmbientOcclusionFactor aoUrp = GetScreenSpaceAmbientOcclusion(screenUV, false);

                // Éclairage directionnel linéaire HDR (le Tonemapping ACES est appliqué par le Volume URP).
                float ndlBrut = dot(n, l);
                bool estVeg = (matId > 0.38 && matId < 0.62);
                float ndl = estVeg
                    ? saturate(abs(ndlBrut) * 0.46 + 0.54)
                    : (matId > 0.60
                        ? saturate(ndlBrut * 0.78 + 0.22)
                        : saturate(ndlBrut * 0.94 + 0.06));
                float jourHemisphere = estSphere ? smoothstep(-0.24, 0.26, dot(upPlanete, l)) : 1.0;

                float ombrageFinal = attenOmbre * aoUrp.directAmbientOcclusion;
                float3 direct = _GfSoleilCouleur.rgb * (ndl * lerp(0.16, 1.38, jourHemisphere) * ombrageFinal);

                // Ambiante hémisphérique modulée par AO géométrique + SSAO URP.
                float hemi = estVeg
                    ? saturate(dot(n, upPlanete) * 0.35 + 0.65)
                    : saturate(dot(n, upPlanete) * 0.5 + 0.5);
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi)
                    * (ao * aoUrp.indirectAmbientOcclusion * (estVeg ? 1.18 : 1.06));

                float3 h = normalize(l + v);
                float spec = pow(saturate(dot(n, h)), specExp) * specMult * saturate(ndlBrut) * jourHemisphere * ombrageFinal;

                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.2);
                float3 rim = lerp(_GfCielCouleur.rgb, _GfSoleilCouleur.rgb, 0.48)
                    * (fresnel * rimForce * aoUrp.indirectAmbientOcclusion * (0.30 + 0.70 * jourHemisphere));

                float backLight = pow(saturate(dot(-v, l)), 2.5) * sssForce * jourHemisphere * attenOmbre;
                float3 sssTeinte = estVeg ? (albedo * float3(1.12, 1.24, 0.72)) : albedo;
                float3 sss = sssTeinte * _GfSoleilCouleur.rgb * backLight;

                // Sortie linéaire HDR propre (zéro double tonemapping).
                float3 eclaire = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec + rim + sss;
                float3 couleurEmissive = albedo * (1.25 + 0.90 * emissif);
                float3 couleur = lerp(eclaire, couleurEmissive, emissif);

                // Brouillard atmosphérique naturaliste avec légère diffusion solaire (inscattering Mie).
                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                float mie = pow(saturate(dot(-v, l)), 6.0) * jourHemisphere;
                float3 colBrouillard = lerp(_GfBrouillardCouleur.rgb, _GfSoleilCouleur.rgb * 1.15, mie * 0.34);
                couleur = lerp(couleur, colBrouillard, saturate(fog * 0.84));

                return half4(couleur, 1.0);
            }
            ENDHLSL
        }

        Pass
        {
            Name "ShadowCaster"
            Tags { "LightMode" = "ShadowCaster" }

            ZWrite On
            ZTest LEqual
            ColorMask 0
            Cull Back

            HLSLPROGRAM
            #pragma vertex ShadowVert
            #pragma fragment ShadowFrag

            #pragma multi_compile_instancing
            #pragma multi_compile_vertex _ _CASTING_PUNCTUAL_LIGHT_SHADOW

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Shadows.hlsl"

            float3 _LightDirection;
            float3 _LightPosition;

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
            };

            Varyings ShadowVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentVegetalWS(posWS, nWS, input.uv);

                #if _CASTING_PUNCTUAL_LIGHT_SHADOW
                    float3 lightDirWS = normalize(_LightPosition - posWS);
                #else
                    float3 lightDirWS = _LightDirection;
                #endif

                float4 posCS = TransformWorldToHClip(ApplyShadowBias(posWS, nWS, lightDirWS));
                o.positionCS = ApplyShadowClamping(posCS);
                return o;
            }

            half4 ShadowFrag(Varyings input) : SV_TARGET
            {
                return 0;
            }
            ENDHLSL
        }

        Pass
        {
            Name "DepthOnly"
            Tags { "LightMode" = "DepthOnly" }

            ZWrite On
            ColorMask R
            Cull Back

            HLSLPROGRAM
            #pragma vertex DepthVert
            #pragma fragment DepthFrag
            #pragma multi_compile_instancing

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
            };

            Varyings DepthVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentVegetalWS(posWS, nWS, input.uv);
                o.positionCS = TransformWorldToHClip(posWS);
                return o;
            }

            half DepthFrag(Varyings input) : SV_TARGET
            {
                return input.positionCS.z;
            }
            ENDHLSL
        }

        Pass
        {
            Name "DepthNormals"
            Tags { "LightMode" = "DepthNormals" }

            ZWrite On
            ZTest LEqual
            Cull Back

            HLSLPROGRAM
            #pragma vertex DepthNormalsVert
            #pragma fragment DepthNormalsFrag
            #pragma multi_compile_instancing

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 normalWS : TEXCOORD0;
            };

            Varyings DepthNormalsVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentVegetalWS(posWS, nWS, input.uv);
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = nWS;
                return o;
            }

            half4 DepthNormalsFrag(Varyings input) : SV_TARGET
            {
                return half4(NormalizeNormalPerPixel(input.normalWS), 0.0);
            }
            ENDHLSL
        }
    }
}
