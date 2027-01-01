Shader "Genofauna/Atmosphere3D"
{
    Properties
    {
        _CouleurJour ("Couleur halo jour", Color) = (0.24, 0.62, 1.0, 1.0)
        _CouleurCrepuscule ("Couleur terminateur", Color) = (1.0, 0.48, 0.22, 1.0)
        _Intensite ("Intensite", Range(0, 2)) = 1.15
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Transparent+4"
            "RenderType" = "Transparent"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Back
        ZWrite Off
        ZTest LEqual
        Blend One One

        Pass
        {
            Name "UniversalForward"
            Tags { "LightMode" = "UniversalForward" }

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
                half4 _CouleurJour;
                half4 _CouleurCrepuscule;
                float _Intensite;
            CBUFFER_END

            float4 _GfSoleilDir;
            float _GfRayonSphere;

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
            };

            Varyings Vert(Attributes input)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(input.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 n = normalize(input.normalWS);
                float3 v = normalize(_WorldSpaceCameraPos.xyz - input.positionWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));

                // Effacement progressif quand la caméra plonge près du sol (ne gêne jamais en gros plan).
                float altCam = length(_WorldSpaceCameraPos.xyz) - max(_GfRayonSphere, 1.0);
                float fadeAlt = smoothstep(55.0, 240.0, altCam);

                // Limbe lumineux (Fresnel Rayleigh).
                float ndv = saturate(dot(n, v));
                float rim = pow(1.0 - ndv, 2.8) * smoothstep(0.0, 0.24, ndv + 0.14);

                // Lumière côté jour + teinte chaude orangée sur le terminateur crépusculaire.
                float ndl = dot(n, l);
                float jour = smoothstep(-0.28, 0.35, ndl);
                float crep = exp(-pow((ndl + 0.04) / 0.26, 2.0));

                float3 teinte = lerp(_CouleurJour.rgb * 0.16, _CouleurJour.rgb, jour);
                teinte = lerp(teinte, _CouleurCrepuscule.rgb, crep * 0.52);

                float3 col = teinte * (rim * _Intensite * fadeAlt);
                return half4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
