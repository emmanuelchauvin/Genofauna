Shader "Genofauna/FaunePBR"
{
    Properties
    {
        _CouleurCorps ("Couleur corps", Color) = (0.45, 0.62, 0.38, 1)
        _CouleurDos ("Couleur dos / motifs", Color) = (0.24, 0.36, 0.22, 1)
        _CouleurVentre ("Couleur ventre", Color) = (0.82, 0.80, 0.72, 1)
        _ParamsPeau ("Peau / Motif / Nocturne / Emissif", Vector) = (0, 0, 0, 0)
        _ParamsAnim ("PhaseMarche / VitFact / PhaseAile / Mode", Vector) = (0, 0, 0, 0)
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

        UNITY_INSTANCING_BUFFER_START(Props)
            UNITY_DEFINE_INSTANCED_PROP(float4, _CouleurCorps)
            UNITY_DEFINE_INSTANCED_PROP(float4, _CouleurDos)
            UNITY_DEFINE_INSTANCED_PROP(float4, _CouleurVentre)
            UNITY_DEFINE_INSTANCED_PROP(float4, _ParamsPeau)
            UNITY_DEFINE_INSTANCED_PROP(float4, _ParamsAnim)
        UNITY_INSTANCING_BUFFER_END(Props)

        float4 _GfSoleilDir;
        float4 _GfSoleilCouleur;
        float4 _GfCielCouleur;
        float4 _GfSolCouleur;
        float4 _GfBrouillardCouleur;
        float _GfBrouillardDensite;
        float _GfModeSphere;
        float _GfOmbresForce;
        float _GfLumiereJour;

        // Animation GPU légère pour LOD1/LOD2 instanciés (zéro os CPU).
        // uv2.x = coordonnée longitudinale [-1 queue .. +1 tête]
        // uv2.y = zone matière (0..0.34 corps, 0.35..0.75 membrane/aile/nageoire/oreille, 0.85..1.0 oeil)
        // uv3.x = décalage de phase de la patte (rad)
        // uv3.y = poids patte [0 hanche .. 1 pied]
        // anim = (phaseMarche, facteurMarche/vitFact, phaseAile ou ampFoule, mode : 0 marche, 1 nage, 2 vol)
        float3 AppliquerAnimGpuFauneOS(float3 posOS, float2 uv2, float2 uv3, float4 anim)
        {
            #ifdef UNITY_INSTANCING_ENABLED
                float phaseMarche = anim.x;
                float vitFact = anim.y;
                float paramZ = anim.z;
                float mode = anim.w; // 0 = marche, 1 = nage, 2 = vol

                if (mode > 1.5 && uv2.y > 0.35 && uv2.y < 0.78)
                {
                    // Battement d'ailes proportionnel à la distance latérale au corps.
                    float ampLat = saturate(abs(posOS.x) * 0.65);
                    posOS.y += sin(paramZ) * ampLat * 0.55;
                }
                else if (mode < 0.5)
                {
                    if (uv3.y > 0.001)
                    {
                        // Cycle de pas asymétrique identique au LOD0 (appui 56 % arrière linéaire, vol 44 % avant lissé).
                        float u = frac((phaseMarche + uv3.x) / 6.2831853);
                        float swingNorm;
                        float liftNorm;
                        if (u < 0.56)
                        {
                            float t = u / 0.56;
                            swingNorm = 1.0 - 2.0 * t;
                            liftNorm = 0.0;
                        }
                        else
                        {
                            float t = (u - 0.56) / 0.44;
                            float s = t * t * (3.0 - 2.0 * t);
                            swingNorm = -1.0 + 2.0 * s;
                            liftNorm = sin(t * 3.14159265);
                        }
                        float w = saturate(uv3.y);
                        float amp = paramZ;
                        posOS.z += swingNorm * amp * w;
                        posOS.y += liftNorm * (amp * 0.65) * w;
                        posOS.z += liftNorm * 0.10 * amp * (4.0 * w * (1.0 - w));
                    }
                    else
                    {
                        float tLong = saturate((0.55 - uv2.x) * 0.8);
                        posOS.y += sin(phaseMarche * 2.0) * 0.055 * vitFact;
                        posOS.x += sin(phaseMarche) * 0.025 * vitFact;
                        posOS.x += sin(phaseMarche - uv2.x * 3.2) * (0.04 + 0.07 * vitFact) * tLong;
                    }
                }
                else
                {
                    float tLong = saturate((0.55 - uv2.x) * 0.8);
                    float ampOnd = 0.14 + 0.16 * vitFact;
                    posOS.x += sin(phaseMarche * 1.8 - uv2.x * 3.2) * ampOnd * tLong;
                }
            #endif
            return posOS;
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

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;   // teinte anatomique locale (carapace/griffes/cornes)
                float2 uv : TEXCOORD0;  // x = dos/ventre [0 ventre .. 1 dos], y = V longitudinal [0..1]
                float2 uv2 : TEXCOORD1; // x = longitudinal [-1..1], y = zone (0 corps, 0.55 SSS, 1.0 oeil)
                float2 uv3 : TEXCOORD2; // x = phase patte (rad), y = poids patte [0..1]
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                float3 positionOS : TEXCOORD2;
                float2 uv : TEXCOORD3;
                float2 uv2 : TEXCOORD4;
                half4 color : COLOR;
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
                return lerp(
                    lerp(lerp(n000, n100, u.x), lerp(n010, n110, u.x), u.y),
                    lerp(lerp(n001, n101, u.x), lerp(n011, n111, u.x), u.y),
                    u.z);
            }

            float Fbm3(float3 p)
            {
                return 0.58 * Noise3(p) + 0.28 * Noise3(p * 2.17 + float3(11.3, 5.7, 17.9))
                    + 0.14 * Noise3(p * 4.53 + float3(3.1, 19.7, 9.3));
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float4 anim = UNITY_ACCESS_INSTANCED_PROP(Props, _ParamsAnim);
                float3 posOS = AppliquerAnimGpuFauneOS(input.positionOS.xyz, input.uv2, input.uv3, anim);
                float3 posWS = TransformObjectToWorld(posOS);
                o.positionWS = posWS;
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
                o.positionOS = posOS;
                o.uv = input.uv;
                o.uv2 = input.uv2;
                o.color = input.color;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(input);

                float4 cCorps = UNITY_ACCESS_INSTANCED_PROP(Props, _CouleurCorps);
                float4 cDos = UNITY_ACCESS_INSTANCED_PROP(Props, _CouleurDos);
                float4 cVentre = UNITY_ACCESS_INSTANCED_PROP(Props, _CouleurVentre);
                float4 pPeau = UNITY_ACCESS_INSTANCED_PROP(Props, _ParamsPeau);

                float typePeau = pPeau.x; // 0 peau, 1 pelage, 2 écailles, 3 chitine, 4 plumes
                float motif = pPeau.y;    // 0 uni, 1 selle/raie dorsale, 2 taches, 3 bandes
                float nocturne = saturate(pPeau.z);
                float emissif = saturate(pPeau.w);

                float3 n = normalize(input.normalWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 versCam = _WorldSpaceCameraPos.xyz - input.positionWS;
                float dist = length(versCam);
                float3 v = versCam / max(dist, 0.0001);
                bool estSphere = _GfModeSphere > 0.5;
                float3 upPlanete = estSphere ? normalize(input.positionWS) : float3(0.0, 1.0, 0.0);

                float zone = input.uv2.y;
                bool estOeil = zone > 0.85;
                bool estMembrane = zone > 0.35 && zone < 0.78;
                float detailProche = 1.0 / (1.0 + dist * 0.015);

                float3 albedo;
                float specMult = 0.24;
                float specExp = 24.0;
                float rimForce = 0.32;
                float sssForce = 0.0;
                float lueurOeil = 0.0;

                if (estOeil)
                {
                    // Cornée sombre brillante + pupille centrée + léger reflet tapetum lucidum nocturne.
                    float distCentre = length(input.uv - float2(0.5, 0.5)) * 2.0;
                    float pupille = smoothstep(0.32, 0.42, distCentre);
                    float3 cIris = lerp(float3(0.03, 0.03, 0.04), lerp(float3(0.18, 0.14, 0.09), cCorps.rgb * 0.45, 0.35), pupille);
                    albedo = lerp(float3(0.02, 0.02, 0.03), cIris, smoothstep(0.18, 0.30, distCentre));
                    float nuitFact = saturate(1.0 - _GfLumiereJour * 1.15);
                    lueurOeil = nocturne * (0.35 + 0.65 * nuitFact) * smoothstep(0.85, 0.25, distCentre);
                    specMult = 1.15;
                    specExp = 96.0;
                    rimForce = 0.25;
                }
                else
                {
                    // Contre-illumination biologique naturelle (ventre clair -> flancs -> dos sombre).
                    float hDos = saturate(input.uv.x);
                    float3 baseCol = lerp(cVentre.rgb, cCorps.rgb, smoothstep(0.10, 0.52, hDos));
                    baseCol = lerp(baseCol, cDos.rgb, smoothstep(0.58, 0.96, hDos));

                    // Motifs génétiques organiques.
                    float masqueMotif = 0.0;
                    if (motif > 0.5 && motif < 1.5)
                    {
                        // Selle / bande dorsale continue.
                        masqueMotif = smoothstep(0.62, 0.86, hDos);
                    }
                    else if (motif >= 1.5 && motif < 2.5)
                    {
                        // Taches / ocelles biologiques naturelles.
                        float cel = Noise3(input.positionOS * 3.8 + float3(0.0, 2.3, 0.0));
                        masqueMotif = smoothstep(0.60, 0.72, cel) * smoothstep(0.32, 0.65, hDos);
                    }
                    else if (motif >= 2.5)
                    {
                        // Bandes transversales (tigrures/zébrures douces).
                        float warp = (Noise3(input.positionOS * 2.4) - 0.5) * 0.65;
                        float bande = sin(input.uv2.x * 16.0 + warp * 5.0) * 0.5 + 0.5;
                        masqueMotif = smoothstep(0.58, 0.82, bande) * smoothstep(0.28, 0.60, hDos);
                    }
                    baseCol = lerp(baseCol, cDos.rgb * 0.72, masqueMotif * 0.72);

                    // Teinte anatomique locale (carapace, griffes, bec, crocs, marques venin).
                    albedo = baseCol * input.color.rgb;

                    // Micro-relief procédural selon typePeau.
                    float3 pMicro = input.positionOS;
                    float relief = 0.0;
                    if (typePeau < 0.5)
                    {
                        // Peau organique souple (amphibiens / xénofaune).
                        relief = (Fbm3(pMicro * 6.5) - 0.5) * 0.16;
                        specMult = 0.34;
                        specExp = 34.0;
                        sssForce = 0.24;
                    }
                    else if (typePeau < 1.5)
                    {
                        // Pelage directionnel soyeux.
                        float3 pFur = float3(pMicro.x * 18.0, pMicro.y * 18.0, pMicro.z * 5.5);
                        relief = (Noise3(pFur) - 0.5) * 0.24;
                        specMult = 0.16;
                        specExp = 16.0;
                        rimForce = 0.48; // effet duvet en contre-jour
                    }
                    else if (typePeau < 2.5)
                    {
                        // Écailles imbriquées.
                        float s1 = sin(pMicro.z * 26.0 + pMicro.y * 10.0);
                        float s2 = sin(pMicro.x * 26.0 - pMicro.z * 12.0);
                        relief = s1 * s2 * 0.18;
                        specMult = 0.46;
                        specExp = 44.0;
                    }
                    else if (typePeau < 3.5)
                    {
                        // Chitine / carapace satinée.
                        relief = (Noise3(pMicro * 9.0) - 0.5) * 0.12;
                        specMult = 0.64;
                        specExp = 60.0;
                        rimForce = 0.44;
                    }
                    else
                    {
                        // Plumage fin.
                        float3 pPlum = float3(pMicro.x * 14.0, pMicro.y * 9.0, pMicro.z * 14.0);
                        relief = (Fbm3(pPlum) - 0.5) * 0.20;
                        specMult = 0.20;
                        specExp = 20.0;
                        rimForce = 0.40;
                    }

                    albedo *= (1.0 + relief * detailProche * 0.45);
                    if (estMembrane)
                    {
                        sssForce = 0.52;
                        specMult *= 0.85;
                    }
                }

                // Ombres cascadées temps réel URP + SSAO.
                float4 shadowCoord = TransformWorldToShadowCoord(input.positionWS, false);
                float attenOmbre = lerp(1.0, (float)SampleMainLightRealtimeShadow(shadowCoord, false), saturate(_GfOmbresForce));
                float2 screenUV = GetNormalizedScreenSpaceUV(input.positionCS);
                AmbientOcclusionFactor aoUrp = GetScreenSpaceAmbientOcclusion(screenUV, false);

                float ndlBrut = dot(n, l);
                float ndl = saturate(ndlBrut * 0.78 + 0.22);
                float jourHemisphere = estSphere ? smoothstep(-0.24, 0.26, dot(upPlanete, l)) : 1.0;

                float ombrage = attenOmbre * aoUrp.directAmbientOcclusion;
                float3 direct = _GfSoleilCouleur.rgb * (ndl * lerp(0.18, 1.35, jourHemisphere) * ombrage);

                float hemi = saturate(dot(n, upPlanete) * 0.5 + 0.5);
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi) * (aoUrp.indirectAmbientOcclusion * 1.08);

                float3 h = normalize(l + v);
                float spec = pow(saturate(dot(n, h)), specExp) * specMult * saturate(ndlBrut) * jourHemisphere * ombrage;

                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.0);
                float3 rim = lerp(_GfCielCouleur.rgb, _GfSoleilCouleur.rgb, 0.45) * (fresnel * rimForce * aoUrp.indirectAmbientOcclusion * (0.35 + 0.65 * jourHemisphere));

                float backLight = pow(saturate(dot(-v, l)), 2.4) * sssForce * jourHemisphere * attenOmbre;
                float3 sss = albedo * float3(1.15, 0.96, 0.78) * _GfSoleilCouleur.rgb * backLight;

                float3 couleur = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec + rim + sss;

                if (lueurOeil > 0.01)
                {
                    couleur += float3(0.95, 0.88, 0.30) * (lueurOeil * 1.65);
                }
                if (emissif > 0.01)
                {
                    couleur = lerp(couleur, albedo * (1.2 + 0.7 * emissif) + float3(0.22, 0.20, 0.08) * emissif, emissif * 0.65);
                }

                // Brouillard atmosphérique Mie.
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
                float2 uv2 : TEXCOORD1;
                float2 uv3 : TEXCOORD2;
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
                float4 anim = UNITY_ACCESS_INSTANCED_PROP(Props, _ParamsAnim);
                float3 posOS = AppliquerAnimGpuFauneOS(input.positionOS.xyz, input.uv2, input.uv3, anim);
                float3 posWS = TransformObjectToWorld(posOS);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);

                #if _CASTING_PUNCTUAL_LIGHT_SHADOW
                    float3 lightDirWS = normalize(_LightPosition - posWS);
                #else
                    float3 lightDirWS = _LightDirection;
                #endif

                float4 posCS = TransformWorldToHClip(ApplyShadowBias(posWS, nWS, lightDirWS));
                o.positionCS = ApplyShadowClamping(posCS);
                return o;
            }

            half4 ShadowFrag(Varyings input) : SV_TARGET { return 0; }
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
                float2 uv2 : TEXCOORD1;
                float2 uv3 : TEXCOORD2;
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
                float4 anim = UNITY_ACCESS_INSTANCED_PROP(Props, _ParamsAnim);
                float3 posOS = AppliquerAnimGpuFauneOS(input.positionOS.xyz, input.uv2, input.uv3, anim);
                o.positionCS = TransformWorldToHClip(TransformObjectToWorld(posOS));
                return o;
            }

            half DepthFrag(Varyings input) : SV_TARGET { return input.positionCS.z; }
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
                float2 uv2 : TEXCOORD1;
                float2 uv3 : TEXCOORD2;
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
                float4 anim = UNITY_ACCESS_INSTANCED_PROP(Props, _ParamsAnim);
                float3 posOS = AppliquerAnimGpuFauneOS(input.positionOS.xyz, input.uv2, input.uv3, anim);
                o.positionCS = TransformWorldToHClip(TransformObjectToWorld(posOS));
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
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
