Shader "Genofauna/Eau3D"
{
    Properties
    {
        _CouleurProfonde ("Couleur profonde", Color) = (0.04, 0.14, 0.24, 0.94)
        _CouleurSurface ("Couleur surface", Color) = (0.14, 0.42, 0.50, 0.80)
        _VaguesEchelle ("Echelle vagues", Float) = 0.22
        _VaguesVitesse ("Vitesse vagues", Float) = 1.05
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
            Name "UniversalForward"
            Tags { "LightMode" = "UniversalForward" }

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareDepthTexture.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareOpaqueTexture.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"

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
            float _GfOmbresForce;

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

                // Vagues 3D multi-directionnelles sans couture sur la sphère.
                float w1 = sin(dot(p, float3(0.93, 0.61, 0.41)) + t);
                float w2 = cos(dot(p, float3(-0.37, 0.77, 1.12)) + t * 0.82);
                float w3 = sin(dot(p, float3(0.48, -0.52, -0.84)) - t * 0.58);
                float w4 = cos(dot(p * 2.4, float3(0.81, -0.63, 0.72)) + t * 1.45);
                float onde = (w1 * 0.38 + w2 * 0.30 + w3 * 0.20 + w4 * 0.12) * atten;

                float dw1 = (w1 - w2 + 0.55 * w4) * 0.052 * atten;
                float dw2 = (w2 + w3 - 0.55 * w4) * 0.052 * atten;
                float3 n = normalize(upEau + t1 * dw1 + t2 * dw2);

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 h = normalize(l + v);

                float jourHemi = estSphere ? smoothstep(-0.22, 0.28, dot(upEau, l)) : 1.0;

                // Ombres portées temps réel sur la surface de l'eau (arbres, falaises, créatures).
                float4 shadowCoord = TransformWorldToShadowCoord(input.positionWS, true);
                float attenOmbre = lerp(1.0, (float)SampleMainLightRealtimeShadow(shadowCoord, true), saturate(_GfOmbresForce));

                // Profondeur optique réelle + réfraction sécurisée (uniquement en vue proche/moyenne).
                float2 screenUV = GetNormalizedScreenSpaceUV(input.positionCS);
                float rawDepth = SampleSceneDepth(screenUV);
                float sceneEyeDepth = LinearEyeDepth(rawDepth, _ZBufferParams);
                float waterEyeDepth = LinearEyeDepth(input.positionCS.z, _ZBufferParams);
                float epaisseurEau = max(0.0, sceneEyeDepth - waterEyeDepth);

                float partProche = 1.0 - smoothstep(260.0, 420.0, dist);
                float2 offsetRefr = float2(dw1, dw2) * (0.18 * saturate(epaisseurEau * 0.35) * atten * partProche);
                float2 uvRefract = clamp(screenUV + offsetRefr, 0.002, 0.998);
                float refractEyeDepth = LinearEyeDepth(SampleSceneDepth(uvRefract), _ZBufferParams);
                float2 uvFinal = (refractEyeDepth >= waterEyeDepth) ? uvRefract : screenUV;
                float epaisseurFinal = max(0.0, (refractEyeDepth >= waterEyeDepth ? refractEyeDepth : sceneEyeDepth) - waterEyeDepth);

                // Absorption optique Beer-Lambert (eau limpide près des berges, bleu-ardoise profond au large).
                float3 transmittance = exp(-epaisseurFinal * float3(0.42, 0.17, 0.11));
                float3 teinteEau = lerp(_CouleurProfonde.rgb, _CouleurSurface.rgb, saturate(transmittance.g * 0.85 + 0.18 * onde))
                    * input.color.rgb;
                float3 lumEau = _GfCielCouleur.rgb * 0.72 + _GfSoleilCouleur.rgb * (0.76 * lerp(0.14, 1.05, jourHemi) * lerp(0.42, 1.0, attenOmbre));
                float3 corpsEau = teinteEau * lumEau;

                // Caustiques douces sur les faibles profondeurs ensoleillées.
                float caust = pow(saturate(0.5 + 0.5 * sin(w1 * 2.8 + w2 * 2.6 + w4 * 1.4)), 4.0)
                    * atten * exp(-epaisseurFinal * 0.28) * attenOmbre * jourHemi;
                corpsEau += _GfSoleilCouleur.rgb * float3(0.18, 0.30, 0.28) * (caust * 0.58);

                float3 fondSousMarin = SampleSceneColor(uvFinal);
                float3 eauAvecFond = lerp(corpsEau, fondSousMarin * transmittance + corpsEau * (1.0 - transmittance), partProche);

                // Écume dynamique de rivage (basée sur la vraie profondeur) + crêtes légères.
                float ecumeBerge = smoothstep(0.72, 0.04, epaisseurFinal + onde * 0.22)
                    * smoothstep(0.005, 0.07, epaisseurFinal) * 0.52 * atten * partProche;
                float ecumeCrete = smoothstep(0.70, 0.96, onde + 0.22 * w4) * atten * 0.16 * jourHemi;
                float3 colEcume = lerp(_GfCielCouleur.rgb * 0.82, float3(0.92, 0.96, 0.98), lerp(0.28, 0.88, jourHemi));
                eauAvecFond = lerp(eauAvecFond, colEcume, saturate(ecumeBerge + ecumeCrete));

                // Reflet Fresnel Schlick (F0 = 0.02, réalisme naturel).
                float ndv = saturate(dot(n, v));
                float fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
                float3 refletCiel = lerp(_GfCielCouleur.rgb * 0.42, _GfCielCouleur.rgb * 1.28 + float3(0.06, 0.10, 0.16), jourHemi);
                float3 eclaire = lerp(eauAvecFond, refletCiel, saturate(fresnel * 0.82));

                // Spéculaire solaire cristallin (atténué sous les ombres d'arbres/falaises).
                float ndh = saturate(dot(n, h));
                float specFin = pow(ndh, 210.0) * (1.85 * atten + 0.28) * jourHemi * attenOmbre;
                float specLarge = pow(ndh, 30.0) * 0.22 * jourHemi * attenOmbre;
                eclaire += _GfSoleilCouleur.rgb * (specFin + specLarge);

                // Brouillard atmosphérique + légère diffusion solaire.
                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                float mie = pow(saturate(dot(-v, l)), 6.0) * jourHemi;
                float3 colBrouillard = lerp(_GfBrouillardCouleur.rgb, _GfSoleilCouleur.rgb * 1.12, mie * 0.30);
                eclaire = lerp(eclaire, colBrouillard, saturate(fog * 0.82));

                // Adoucissement parfait du bord d'eau au contact exact de la berge (zéro arête polygonale dure).
                float alphaBerge = lerp(1.0, saturate(epaisseurFinal * 4.5), partProche);
                float alphaDist = lerp(lerp(0.92, 0.98, fresnel), 0.96, 1.0 - partProche);
                float alpha = saturate(alphaDist * alphaBerge * input.color.a);
                return half4(eclaire, alpha);
            }
            ENDHLSL
        }
    }
}
