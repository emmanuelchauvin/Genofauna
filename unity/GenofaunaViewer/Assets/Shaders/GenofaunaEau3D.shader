Shader "Genofauna/Eau3D"
{
    Properties
    {
        _CouleurProfonde ("Couleur profonde", Color) = (0.07, 0.24, 0.42, 0.84)
        _CouleurSurface ("Couleur surface", Color) = (0.16, 0.48, 0.68, 0.78)
        _VaguesEchelle ("Echelle vagues", Float) = 0.22
        _VaguesVitesse ("Vitesse vagues", Float) = 1.15
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Transparent"
            "RenderType" = "Transparent"
            "RenderPipeline" = "UniversalPipeline"
        }

        Cull Off
        ZWrite Off
        ZTest LEqual
        Blend SrcAlpha OneMinusSrcAlpha

        Pass
        {
            Name "GenofaunaEau3D"

            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Frag

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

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
                float dist = length(_WorldSpaceCameraPos.xyz - input.positionWS);
                // Atténue les vagues à longue distance pour éviter tout moiré sur l'océan.
                float atten = 1.0 / (1.0 + dist * 0.0065);
                float t = _Time.y * _VaguesVitesse;
                float2 p = input.positionWS.xz * (_VaguesEchelle * 0.55);

                // Ondulations douces à trois fréquences non alignées.
                float w1 = sin(p.x * 0.93 + p.y * 0.41 + t);
                float w2 = cos(p.x * 0.37 - p.y * 1.12 + t * 0.78);
                float w3 = sin((p.x - p.y) * 0.24 - t * 0.52);
                float onde = (w1 * 0.45 + w2 * 0.35 + w3 * 0.20) * atten;

                float3 n = normalize(float3((w1 - w2) * 0.032 * atten, 1.0, (w1 + w2) * 0.032 * atten));

                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 v = normalize(_WorldSpaceCameraPos.xyz - input.positionWS);
                float3 h = normalize(l + v);

                float fresnel = pow(1.0 - saturate(dot(n, v)), 3.2);
                float spec = pow(saturate(dot(n, h)), 56.0) * (0.75 * atten + 0.15);

                float3 teinte = lerp(_CouleurProfonde.rgb, _CouleurSurface.rgb, saturate(0.45 + 0.30 * onde)) * input.color.rgb;
                float3 eclaire = teinte * (_GfCielCouleur.rgb * 0.72 + _GfSoleilCouleur.rgb * 0.65);
                eclaire = lerp(eclaire, _GfCielCouleur.rgb * 1.05, fresnel * 0.40);
                eclaire += _GfSoleilCouleur.rgb * spec;

                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                eclaire = lerp(eclaire, _GfBrouillardCouleur.rgb, saturate(fog * 0.85));

                float alpha = saturate(_CouleurSurface.a * input.color.a + fresnel * 0.14);
                return half4(eclaire, alpha);
            }
            ENDHLSL
        }
    }
}
