Shader "Genofauna/Nuages3D"
{
    Properties
    {
        _CouleurNuage ("Couleur nuages", Color) = (0.96, 0.98, 1.0, 1.0)
        _Couverture ("Couverture", Range(0, 1)) = 0.44
        _Vitesse ("Vitesse derive", Float) = 0.009
    }

    SubShader
    {
        Tags
        {
            "Queue" = "Transparent+2"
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

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            CBUFFER_START(UnityPerMaterial)
                half4 _CouleurNuage;
                float _Couverture;
                float _Vitesse;
            CBUFFER_END

            float4 _GfSoleilDir;
            float4 _GfSoleilCouleur;
            float4 _GfCielCouleur;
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

            float FbmNuage(float3 p)
            {
                float v = 0.0;
                float amp = 0.52;
                v += amp * Noise3(p); p = p * 2.07 + float3(7.3, -4.1, 11.7); amp *= 0.5;
                v += amp * Noise3(p); p = p * 2.03 + float3(-5.9, 9.2, 3.4); amp *= 0.5;
                v += amp * Noise3(p); p = p * 2.01 + float3(3.1, 6.4, -8.8); amp *= 0.5;
                v += amp * Noise3(p);
                return v;
            }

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
                // S'estompe complètement quand on zoome près du sol pour laisser la vue dégagée.
                float altCam = length(_WorldSpaceCameraPos.xyz) - max(_GfRayonSphere, 1.0);
                float fadeAlt = smoothstep(140.0, 380.0, altCam);
                if (fadeAlt <= 0.001) discard;

                float3 n = normalize(input.normalWS);
                float3 l = normalize(_GfSoleilDir.xyz + float3(0.0, 0.0001, 0.0));

                // Dérive atmosphérique lente autour de l'axe polaire + légers tourbillons.
                float ang = _Time.y * _Vitesse;
                float cA = cos(ang), sA = sin(ang);
                float3 pRot = float3(n.x * cA - n.z * sA, n.y, n.x * sA + n.z * cA);
                float3 pEtire = float3(pRot.x * 3.4, pRot.y * 4.8, pRot.z * 3.4);
                float warp = Noise3(pEtire * 1.2 + float3(0.0, _Time.y * 0.012, 0.0));
                float dens = FbmNuage(pEtire + float3(warp * 0.75, 0.0, -warp * 0.75));

                float seuil = 1.0 - _Couverture;
                float masque = smoothstep(seuil, seuil + 0.24, dens);
                float alpha = masque * 0.44 * fadeAlt;
                if (alpha <= 0.004) discard;

                float ndl = dot(n, l);
                float jour = smoothstep(-0.22, 0.28, ndl);
                float crep = exp(-pow((ndl + 0.02) / 0.24, 2.0));

                float3 cJour = _CouleurNuage.rgb * (_GfSoleilCouleur.rgb * 0.88 + _GfCielCouleur.rgb * 0.32);
                float3 cNuit = float3(0.10, 0.14, 0.24);
                float3 cCrep = float3(1.0, 0.56, 0.34);
                float3 col = lerp(cNuit, cJour, jour);
                col = lerp(col, cCrep, crep * 0.45);

                return half4(col, alpha);
            }
            ENDHLSL
        }
    }
}
