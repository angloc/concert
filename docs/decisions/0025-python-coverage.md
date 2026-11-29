# 0025: Apply the Python coverage floor to the whole repository

## Status

Accepted

## Context

The band and mix modules need short, independent test inputs to exercise the same renderers as the full production. The browser tests already use a complete page. Measuring its generator also covers the real interactions between the audio stages.

## Decision

Pass the timed arrangement, pitch shift and output directory to the band renderer. Pass the voice file, stem directory, duration and effect timing to the mixer. The stage commands supply the Danny Boy inputs. Module tests supply short inputs in temporary directories.

Apply the 95% statement coverage floor to both Python packages, including worker processes and stage commands. Measure the package stages during the test target and test the resulting page in the browsers. Coverage measures the Python processes and adds no code or data to the published page.

## Consequences

The renderer interfaces live in the band and mix modules. The coverage floor and test orchestration are project-wide. The remaining transitional exemption in [decision 0015](0015-transitional-compliance.md) ends.
