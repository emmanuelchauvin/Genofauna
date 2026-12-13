Shader "Genofauna/Monde3D"
{
    Properties
    {
        _Brillance ("Brillance speculaire", Range(0, 1)) = 0.22
        _Rugosite ("Exposant speculaire", Range(4, 64)) = 18.0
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

            // Globales pilotées par RenduTerrain3D selon le cycle jour/nuit du cœur Rust.
            float4 _GfSoleilDir;
            float4 _GfSoleilCouleur;
            float4 _GfCielCouleur;
            float4 _GfSolCouleur;
            float4 _GfBrouillardCouleur;
            float _GfBrouillardDensite;

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float4 color : COLOR;
                float2 uv : TEXCOORD0; // uv.x = facteur émissif [0..1] (yeux nocturnes, ponts, sélection)
            };

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float3 normalWS : TEXCOORD1;
                half4 color : COLOR;
                float emissif : TEXCOORD2;
            };

            Varyings Vert(Attributes input)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(input.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.normalWS = TransformObjectToWorldNormal(input.normalOS);
                o.color = input.color;
                o.emissif = input.uv.x;
                return o;
            }

            half4 Frag(Varyings input) : SV_Target
            {
                float3 n = normalize(input.normalWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));
                float3 v = normalize(_WorldSpaceCameraPos.xyz - input.positionWS);

                // Lumière directionnelle (Lambert adouci pour sculpter pentes et reliefs).
                float ndl = saturate(dot(n, l) * 0.85 + 0.15);
                float3 direct = _GfSoleilCouleur.rgb * ndl;

                // Ambiante hémisphérique ciel / sol.
                float hemi = saturate(n.y * 0.5 + 0.5);
                float3 ambiant = lerp(_GfSolCouleur.rgb, _GfCielCouleur.rgb, hemi);

                // Reflet spéculaire léger (dos des créatures, pics enneigés).
                float3 h = normalize(l + v);
                float spec = pow(saturate(dot(n, h)), _Rugosite) * _Brillance * saturate(dot(n, l));

                float3 albedo = input.color.rgb;
                float3 eclaire = albedo * (ambiant + direct) + _GfSoleilCouleur.rgb * spec;

                // Émissif (yeux nocturnes, ponts ouverts, anneau de sélection) préservé la nuit.
                float3 couleur = lerp(eclaire, albedo * 1.25, saturate(input.emissif));

                // Brouillard atmosphérique léger pour la profondeur sur les grands espaces 400×400.
                float dist = length(_WorldSpaceCameraPos.xyz - input.positionWS);
                float fog = 1.0 - exp(-dist * _GfBrouillardDensite);
                couleur = lerp(couleur, _GfBrouillardCouleur.rgb, saturate(fog * 0.85));

                return half4(couleur, 1.0);
            }
            ENDHLSL
        }
    }
}
