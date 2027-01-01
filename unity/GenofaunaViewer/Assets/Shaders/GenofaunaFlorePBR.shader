Shader "Genofauna/FlorePBR"
{
    Properties
    {
        _MainTex ("Texture diffuse / RGBA", 2D) = "white" {}
        _BumpMap ("Normal map (nor_gl)", 2D) = "bump" {}
        _Cutoff ("Seuil alpha-cutout", Range(0.05, 0.90)) = 0.40
        _EstFeuillage ("Feuillage alpha-cutout (0/1)", Float) = 1.0
        _ForceNormale ("Force normale", Range(0.0, 2.0)) = 0.75
        _ForceVent ("Amplitude vent", Range(0.0, 1.0)) = 0.28
        _ModeCull ("Cull (0=Off, 2=Back)", Float) = 0.0
        _CouleurInstance ("Teinte instance", Color) = (1, 1, 1, 1)
    }

    SubShader
    {
        Tags
        {
            "Queue" = "AlphaTest"
            "RenderType" = "TransparentCutout"
            "RenderPipeline" = "UniversalPipeline"
        }

        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

        TEXTURE2D(_MainTex); SAMPLER(sampler_MainTex);
        TEXTURE2D(_BumpMap); SAMPLER(sampler_BumpMap);

        CBUFFER_START(UnityPerMaterial)
            float4 _MainTex_ST;
            float _Cutoff;
            float _EstFeuillage;
            float _ForceNormale;
            float _ForceVent;
            float _ModeCull;
        CBUFFER_END

        UNITY_INSTANCING_BUFFER_START(Props)
            UNITY_DEFINE_INSTANCED_PROP(float4, _CouleurInstance)
        UNITY_INSTANCING_BUFFER_END(Props)

        // Globales pilotées par RenduTerrain3D (soleil, ciel, brouillard, sphère).
        float4 _GfSoleilDir;
        float4 _GfSoleilCouleur;
        float4 _GfCielCouleur;
        float4 _GfSolCouleur;
        float4 _GfBrouillardCouleur;
        float _GfBrouillardDensite;
        float _GfModeSphere;
        float _GfOmbresForce;

        // Vent ancré à la racine via color.a (0.0 = fixe au sol, 1.0 = cime/pointe souple).
        float3 AppliquerVentFloreWS(float3 posWS, float poidsVent)
        {
            float w = saturate(poidsVent);
            if (w > 0.001)
            {
                float3 upLoc = (_GfModeSphere > 0.5) ? normalize(posWS) : float3(0.0, 1.0, 0.0);
                float3 refA = abs(upLoc.y) < 0.92 ? float3(0.0, 1.0, 0.0) : float3(0.0, 0.0, 1.0);
                float3 vent1 = normalize(cross(refA, upLoc));
                float3 vent2 = cross(upLoc, vent1);

                float souplesse = w * w;
                float ph1 = _Time.y * 1.45 + dot(posWS, float3(0.11, 0.06, 0.14));
                float ph2 = _Time.y * 3.05 + dot(posWS, float3(0.36, 0.24, -0.32));
                float ph3 = _Time.y * 5.60 + dot(posWS, float3(-0.68, 0.44, 0.52));
                float raf = sin(ph1) * 0.62 + sin(ph2) * 0.28 + sin(ph3) * 0.10;
                float lat = cos(ph1 * 0.84 + 1.1) * 0.35 + sin(ph2 * 0.92) * 0.14;
                posWS += (vent1 * raf + vent2 * lat) * (_ForceVent * souplesse);
            }
            return posWS;
        }
        ENDHLSL

        Pass
        {
            Name "UniversalForward"
            Tags { "LightMode" = "UniversalForward" }

            Cull [_ModeCull]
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
                float4 color : COLOR;   // rgb = teinte/AO sommet, a = poids vent [0..1]
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                float2 uv : TEXCOORD2;
                half4 color : COLOR;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            // Perturbation de normale OpenGL (nor_gl) robuste sans tangentes précalculées.
            float3 PerturberNormaleSansTangente(float3 nWS, float3 posWS, float2 uv, float3 nMap)
            {
                float3 dp1 = ddx(posWS);
                float3 dp2 = ddy(posWS);
                float2 duv1 = ddx(uv);
                float2 duv2 = ddy(uv);

                float3 dp2perp = cross(dp2, nWS);
                float3 dp1perp = cross(nWS, dp1);
                float3 T = dp2perp * duv1.x + dp1perp * duv2.x;
                float3 B = dp2perp * duv1.y + dp1perp * duv2.y;
                float invMax = rsqrt(max(dot(T, T), dot(B, B)) + 1e-8);
                return normalize(T * (nMap.x * invMax) + B * (nMap.y * invMax) + nWS * nMap.z);
            }

            Varyings Vert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                posWS = AppliquerVentFloreWS(posWS, input.color.a);

                o.positionWS = posWS;
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
                o.uv = input.uv * _MainTex_ST.xy + _MainTex_ST.zw;
                o.color = input.color;
                return o;
            }

            half4 Frag(Varyings input, FRONT_FACE_TYPE face : FRONT_FACE_SEMANTIC) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(input);

                float4 tex = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, input.uv);
                bool estFeuillage = _EstFeuillage > 0.5;
                if (estFeuillage)
                {
                    clip(tex.a - _Cutoff);
                }

                float3 albedo = tex.rgb * input.color.rgb;
                #ifdef UNITY_INSTANCING_ENABLED
                    half4 teinteInst = UNITY_ACCESS_INSTANCED_PROP(Props, _CouleurInstance);
                    if (teinteInst.a > 0.001h) albedo *= teinteInst.rgb;
                #endif
                if (estFeuillage)
                {
                    albedo = lerp(albedo, pow(max(albedo, 0.0005), 0.82), 0.38) * 1.12;
                }

                float3 n = normalize(input.normalWS);
                if (estFeuillage && !IS_FRONT_VFACE(face, true, false))
                {
                    n = -n;
                }

                float3 nMap = SAMPLE_TEXTURE2D(_BumpMap, sampler_BumpMap, input.uv).rgb * 2.0 - 1.0;
                nMap.xy *= _ForceNormale;
                nMap.z = max(nMap.z, 0.25);
                n = PerturberNormaleSansTangente(n, input.positionWS, input.uv, nMap);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 versCam = _WorldSpaceCameraPos.xyz - input.positionWS;
                float dist = length(versCam);
                float3 v = versCam / max(dist, 0.0001);
                bool estSphere = _GfModeSphere > 0.5;
                float3 upPlanete = estSphere ? normalize(input.positionWS) : float3(0.0, 1.0, 0.0);

                // Ombres cascadées temps réel URP + SSAO.
                float4 shadowCoord = TransformWorldToShadowCoord(input.positionWS, false);
                float attenOmbre = lerp(1.0, (float)SampleMainLightRealtimeShadow(shadowCoord, false), saturate(_GfOmbresForce));
                float2 screenUV = GetNormalizedScreenSpaceUV(input.positionCS);
                AmbientOcclusionFactor aoUrp = GetScreenSpaceAmbientOcclusion(screenUV, false);

                float ndlBrut = dot(n, l);
                float ndl = estFeuillage
                    ? saturate(ndlBrut * 0.58 + 0.42)
                    : saturate(ndlBrut * 0.92 + 0.08);
                float jourHemisphere = estSphere ? smoothstep(-0.24, 0.26, dot(upPlanete, l)) : 1.0;

                float ombrageFinal = attenOmbre * aoUrp.directAmbientOcclusion;
                float3 direct = _GfSoleilCouleur.rgb * (ndl * lerp(0.16, 1.38, jourHemisphere) * ombrageFinal);

                float hemi = estFeuillage
                    ? saturate(dot(n, upPlanete) * 0.35 + 0.65)
                    : saturate(dot(n, upPlanete) * 0.5 + 0.5);
                float aoSommet = estFeuillage ? lerp(0.80, 1.08, saturate(input.color.a)) : 1.0;
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi)
                    * (aoSommet * aoUrp.indirectAmbientOcclusion * (estFeuillage ? 1.42 : 1.0));

                float3 h = normalize(l + v);
                float specMult = estFeuillage ? 0.14 : 0.06;
                float specExp = estFeuillage ? 18.0 : 12.0;
                float spec = pow(saturate(dot(n, h)), specExp) * specMult * saturate(ndlBrut) * jourHemisphere * ombrageFinal;

                // Translucidité chaude (subsurface chlorophylle) sur feuillage en contre-jour.
                float backLight = estFeuillage
                    ? pow(saturate(dot(-v, l)), 2.4) * 0.48 * jourHemisphere * attenOmbre
                    : 0.0;
                float3 sss = albedo * float3(1.18, 1.28, 0.68) * _GfSoleilCouleur.rgb * backLight;

                float3 couleur = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec + sss;
                if (estFeuillage)
                {
                    float rimFeuil = pow(1.0 - saturate(abs(dot(n, v))), 2.6) * 0.16;
                    couleur += _GfCielCouleur.rgb * albedo * rimFeuil;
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
            Cull [_ModeCull]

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
                float4 color : COLOR;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            Varyings ShadowVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentFloreWS(posWS, input.color.a);

                #if _CASTING_PUNCTUAL_LIGHT_SHADOW
                    float3 lightDirWS = normalize(_LightPosition - posWS);
                #else
                    float3 lightDirWS = _LightDirection;
                #endif

                float4 posCS = TransformWorldToHClip(ApplyShadowBias(posWS, nWS, lightDirWS));
                o.positionCS = ApplyShadowClamping(posCS);
                o.uv = input.uv * _MainTex_ST.xy + _MainTex_ST.zw;
                return o;
            }

            half4 ShadowFrag(Varyings input) : SV_TARGET
            {
                UNITY_SETUP_INSTANCE_ID(input);
                if (_EstFeuillage > 0.5)
                {
                    float a = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, input.uv).a;
                    clip(a - _Cutoff);
                }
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
            Cull [_ModeCull]

            HLSLPROGRAM
            #pragma vertex DepthVert
            #pragma fragment DepthFrag
            #pragma multi_compile_instancing

            struct Attributes
            {
                float4 positionOS : POSITION;
                float4 color : COLOR;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            Varyings DepthVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                posWS = AppliquerVentFloreWS(posWS, input.color.a);
                o.positionCS = TransformWorldToHClip(posWS);
                o.uv = input.uv * _MainTex_ST.xy + _MainTex_ST.zw;
                return o;
            }

            half DepthFrag(Varyings input) : SV_TARGET
            {
                UNITY_SETUP_INSTANCE_ID(input);
                if (_EstFeuillage > 0.5)
                {
                    float a = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, input.uv).a;
                    clip(a - _Cutoff);
                }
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
            Cull [_ModeCull]

            HLSLPROGRAM
            #pragma vertex DepthNormalsVert
            #pragma fragment DepthNormalsFrag
            #pragma multi_compile_instancing

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;
                float2 uv : TEXCOORD0;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 normalWS : TEXCOORD0;
                float2 uv : TEXCOORD1;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            Varyings DepthNormalsVert(Attributes input)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(input);
                UNITY_TRANSFER_INSTANCE_ID(input, o);
                float3 posWS = TransformObjectToWorld(input.positionOS.xyz);
                float3 nWS = TransformObjectToWorldNormal(input.normalOS);
                posWS = AppliquerVentFloreWS(posWS, input.color.a);
                o.positionCS = TransformWorldToHClip(posWS);
                o.normalWS = nWS;
                o.uv = input.uv * _MainTex_ST.xy + _MainTex_ST.zw;
                return o;
            }

            half4 DepthNormalsFrag(Varyings input, FRONT_FACE_TYPE face : FRONT_FACE_SEMANTIC) : SV_TARGET
            {
                UNITY_SETUP_INSTANCE_ID(input);
                if (_EstFeuillage > 0.5)
                {
                    float a = SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, input.uv).a;
                    clip(a - _Cutoff);
                }
                float3 n = NormalizeNormalPerPixel(input.normalWS);
                if (_EstFeuillage > 0.5 && !IS_FRONT_VFACE(face, true, false)) n = -n;
                return half4(n, 0.0);
            }
            ENDHLSL
        }
    }
}
