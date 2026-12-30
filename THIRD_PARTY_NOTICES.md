# Third-party notices

## Scope

EcoRight's original source code is offered under MIT OR Apache-2.0. Dependencies
and their assets retain their own copyrights and licences; the root project
licence does not replace those terms. `Cargo.lock` and
`mobile/ecoright-mobile/package-lock.json` identify the dependency versions.

The replacement brand mark and its generated SVG/PNG assets are constructed from
project-authored geometry, not an Ionicons glyph. See `brand/README.md`. This does
not remove the attribution obligations for third-party UI components.

## Mobile UI icons

The mobile UI uses **Ionicons** through **@expo/vector-icons**, whose implementation
includes **react-native-vector-icons**. Imports target only the Ionicons module;
other font families must not be included accidentally in release bundles.

- Ionicons: https://github.com/ionic-team/ionicons — MIT.
  Licence reference: https://github.com/ionic-team/ionicons/blob/v8.0.13/LICENSE
  (upstream licence text; this tag is not a claim about the bundled font version).
- @expo/vector-icons: https://github.com/expo/vector-icons — MIT.
- react-native-vector-icons: https://github.com/oblador/react-native-vector-icons — MIT.

The following notices are retained for these components:

```text
The MIT License (MIT)

Copyright (c) 2015-present Ionic (http://ionic.io/)
Copyright (c) 2015 Joel Arvidsson
Copyright (c) 2020 650 Industries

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

## Other software and release artifacts

This file is not a claim that every dependency uses MIT, or a complete licence
inventory for arbitrary binaries. In particular, build-time packages and
runtime-distributed code are different sets. A licence identifier in a lockfile
alone does not fulfil every redistribution obligation.

For source-only distribution, do not vendor dependency code or font files unless
their notices are preserved. For Rust executables, mobile installations and
container images, release maintainers must inventory the exact included code,
collect applicable dependency copyright/licence/NOTICE files, and satisfy any
source-availability requirements. Container base-system packages retain their
own notices, typically under `/usr/share/doc`; do not delete them to reduce image
size. The project licence files shipped under `/usr/share/licenses/ecoright/`
are project notices, not a substitute for dependency compliance.

The root Web ZIP includes this file and the project licences. Native/mobile
release maintainers must also make bundled notices accessible to recipients.
Repeat the inventory when updating dependencies or changing bundle contents.

## Documentation and policy references

The code of conduct credits its upstream in `CODE_OF_CONDUCT.md`. The Singapore
rule set and documentation are covered by `LICENSE-CONTENT` only to the extent
that the project has the relevant rights; public factual information is not a
claim to ownership of an agency's wording, logos or publications. Maintainers
must verify the provenance of contributed text before release. No endorsement
by a government agency or model provider is implied.
