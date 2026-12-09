# Third-party notices

Gitwright — Copyright 2026 Mouhssine Ech-Chaair (ChaairSoft).

Gitwright itself is licensed under the MIT License; see `LICENSE`. This file lists the
third-party components whose licenses require attribution. None of them are covered by the
MIT grant above.

## Bundled fonts

The editor and interface bundle these families:

| Family | Package |
|---|---|
| Inter | `@fontsource-variable/inter` |
| Source Sans 3 | `@fontsource-variable/source-sans-3` |
| Noto Sans Arabic | `@fontsource-variable/noto-sans-arabic` |
| Cairo | `@fontsource-variable/cairo` |
| IBM Plex Sans Arabic | `@fontsource/ibm-plex-sans-arabic` |
| JetBrains Mono | `@fontsource-variable/jetbrains-mono` |
| Fira Code | `@fontsource-variable/fira-code` |

Each family is distributed under the **SIL Open Font License, Version 1.1**, with the
copyright held by its authors (the Inter Project, Google Inc., the Noto Project, the Cairo
Project, IBM Corp., the JetBrains Mono Project and the Fira Code Project respectively). The
full license text is reproduced at the end of this file.

## Markdown rendering

| Package | License |
|---|---|
| `react-markdown` | MIT |
| `remark-gfm` | MIT |
| `remark-breaks` | MIT |

## Bundled WebKitGTK libraries

The Linux **AppImage** bundles the WebKitGTK stack that Tauri links against, including
`libwebkit2gtk`, `libjavascriptcoregtk` and their dependencies. Those libraries are
distributed under the **GNU Lesser General Public License, version 2.1 or later**, with some
parts under permissive licenses.

Redistributing the AppImage therefore also means:

- including the LGPL text and the upstream copyright notices;
- making the corresponding library source available, or providing a written offer to supply
  it;
- allowing the libraries to be replaced, which the AppImage format permits.

The `.deb` and `.rpm` packages do not bundle these libraries; they use the system packages
instead.

## Application libraries

Rust crates and npm packages retain their own licenses. `src-tauri/Cargo.lock` and
`package-lock.json` record the exact resolved versions.

Gitwright is not affiliated with or endorsed by any of the upstream projects it depends on.
The Gitwright name and icon are project marks; see `SECURITY.md` for the vulnerability
policy.

---

## SIL Open Font License, Version 1.1

Copyright (c) 2007, SIL International (https://scripts.sil.org/OFL).

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide development of
collaborative font projects, to support the font creation efforts of academic and linguistic
communities, and to provide a free and open framework in which fonts may be shared and
improved in partnership with others.

The OFL allows the licensed fonts to be used, studied, modified and redistributed freely as
long as they are not sold by themselves. The fonts, including any derivative works, can be
bundled, embedded, redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives, however, cannot be
released under any other type of license. The requirement for fonts to remain under this
license does not apply to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright Holder(s) under this
license and clearly marked as such. This may include source files, build scripts and
documentation.

"Reserved Font Name" refers to any names specified as such after the copyright statement(s).

"Original Version" refers to the collection of Font Software components as distributed by the
Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting, or substituting — in
part or in whole — any of the components of the Original Version, by changing formats or by
porting the Font Software to a new environment.

"Author" refers to any designer, engineer, programmer, technical writer or other person who
contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining a copy of the Font
Software, to use, study, copy, merge, embed, modify, redistribute, and sell modified and
unmodified copies of the Font Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components, in Original or Modified
   Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled, redistributed and/or
   sold with any software, provided that each copy contains the above copyright notice and
   this license. These can be included either as stand-alone text files, human-readable
   headers or in the appropriate machine-readable metadata fields within text or binary files
   as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font Name(s) unless explicit
   written permission is granted by the corresponding Copyright Holder. This restriction only
   applies to the primary font name as presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font Software shall not be
   used to promote, endorse or advertise any Modified Version, except to acknowledge the
   contribution(s) of the Copyright Holder(s) and the Author(s) or with their explicit written
   permission.

5) The Font Software, modified or unmodified, in part or in whole, must be distributed
   entirely under this license, and must not be distributed under any other license. The
   requirement for fonts to remain under this license does not apply to any document created
   using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL
THE COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING ANY
GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF THE USE OR INABILITY TO USE THE FONT
SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.
