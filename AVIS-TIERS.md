# Avis de tiers

Les données de `contenu/` ont leur origine et leur licence dans [`contenu/ORIGINES.tsv`](contenu/ORIGINES.tsv).

## Code

**Nutation IAU 2000B et formules de rotation de la Terre** (`crates/monde/src/rotation_terre.rs`, `orientation.rs`), dérivées d'ERFA 2.0.1. ERFA dérive de la bibliothèque SOFA. Ce n'est pas SOFA, et le code d'ici n'est ni fourni ni approuvé par SOFA.

**Mesures de la rotation de la Terre** (`crates/monde/src/rotation_terre.rs`) : IERS, série EOP 20 C04, centre de l'orientation de la Terre de l'Observatoire de Paris.

**Courbe de sortie** (`crates/rendu/src/shaders/sortie.wgsl`) : ajustement d'ACES par Stephen Hill, publié dans [BakingLab](https://github.com/TheRealMJP/BakingLab) sous licence MIT, © 2016 MJP.

**Diffusion multiple de l'air** (`crates/rendu/src/shaders/tables.wgsl`) : écrite d'après l'article de Sébastien Hillaire, *A Scalable and Production Ready Sky and Atmosphere Rendering Technique*, 2020. Paramétrage des tables d'après Éric Bruneton et Fabrice Neyret, 2008.

**Agrandissement de l'image** (`crates/rendu/src/shaders/agrandir.wgsl`) : adapté d'EASU, de [FidelityFX Super Resolution 1](https://github.com/GPUOpen-Effects/FidelityFX-FSR), licence MIT, © 2021 Advanced Micro Devices, Inc. Même texte de licence MIT que ci-dessous.

**Formes et lumière des nuages** (`crates/rendu/src/formes.rs`, `shaders/nuages.wgsl`, `pres.wgsl`, `lueur.wgsl`) : visibilité du Soleil rangée dans un volume, lumière rebondie en trois ordres et bourgeons, adaptés de `sat-clouds-lab` (Sam, 2026) et de [cloud-lab](https://github.com/lovisdotio/cloud-lab), licence MIT, © Lovis Odin.

**Nuages du 2 octobre 2026** (`contenu/terre/nuages`) : produits VIIRS de NOAA-20 et NOAA-21, [données ouvertes de la NOAA](https://registry.opendata.aws/noaa-jpss/), dérivées et moyennées. La NOAA n'approuve pas ce programme.

**Bibliothèques Rust liées au programme** : leurs avis sont réunis dans `LICENCES-TIERS.txt`, livré avec chaque paquet et écrit par `kerr-controle licences`.

**DirectX Shader Compiler** (versions Windows seulement) : © Microsoft Corporation et les auteurs de LLVM, sous licence [University of Illinois / NCSA](https://github.com/microsoft/DirectXShaderCompiler/blob/main/LICENSE.TXT). Compilé par le projet [mach-dxcompiler](https://github.com/hexops/mach-dxcompiler) et contenu dans le programme.

**Catalogue d'étoiles** (`contenu/ciel/etoiles.keto`) : base HYG 4.1 de David Nash, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Le fichier dérivé, converti et trié par éclat, est sous la même licence.

Texte de la licence de BakingLab :

```text
MIT License

Copyright (c) 2016 MJP

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Texte de la licence de cloud-lab :

```text
MIT License

Copyright (c) 2026 Lovis Odin

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Texte de la licence d'ERFA :

```text
Copyright (C) 2013-2021, NumFOCUS Foundation.
All rights reserved.

This library is derived, with permission, from the International
Astronomical Union's "Standards of Fundamental Astronomy" library,
available from http://www.iausofa.org.

The ERFA version is intended to retain identical
functionality to the SOFA library, but made distinct through
different function and file names, as set out in the SOFA license
conditions. The SOFA original has a role as a reference standard
for the IAU and IERS, and consequently redistribution is permitted only
in its unaltered state. The ERFA version is not subject to this
restriction and therefore can be included in distributions which do not
support the concept of "read only" software.

Although the intent is to replicate the SOFA API (other than replacement of
prefix names) and results (with the exception of bugs; any that are
discovered will be fixed), SOFA is not responsible for any errors found
in this version of the library.

If you wish to acknowledge the SOFA heritage, please acknowledge that
you are using a library derived from SOFA, rather than SOFA itself.


TERMS AND CONDITIONS

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1 Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.

2 Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

3 Neither the name of the Standards Of Fundamental Astronomy Board, the
   International Astronomical Union nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
