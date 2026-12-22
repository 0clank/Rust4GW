# Status

Kept up to date by the orchestrator. Packages are described in `orchestrator.md`.

| Package | State | Branch | Waits for |
|---|---|---|---|
| A1 Workspace | waiting | | |
| A2 Shared interfaces | waiting | | A1 |
| B1 Pattern scanner | waiting | | A2 |
| B2 Injected code and queue | waiting | | A2 |
| B3 ID tables | waiting | | A1 |
| B4 JSON bots: reading | waiting | | A2 |
| B5 Simulated game | waiting | | A2 |
| B6 Window | waiting | | A2 |
| C1 Attach and read | waiting | | B1 |
| C2 Hook and first commands | waiting | | B2, gate 1 |
| D1 Travel, NPCs, vanquish state | waiting | | gate 2, B3, B5 |
| D2 Moving and fighting | waiting | | A2, B5 |
| D3 Mount Qinkai | waiting | | B4, D1, D2 |

## Gates

| Gate | State | Result |
|---|---|---|
| 1 Reading | not tested | |
| 2 First commands | not tested | |
| 3 First vanquish | not tested | |

## Decisions since the start

None yet.

## Open questions

See the end of `plan.md`.
