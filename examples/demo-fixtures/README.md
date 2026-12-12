# Demo fixtures

The files an "agent" adds during the walkthrough in [`../demo.sh`](../demo.sh).
They are applied to a throwaway copy of [`../vet-clinic`](../vet-clinic), never
to the example itself.

| File | Used in the walkthrough to |
| --- | --- |
| `pets-vaccines.html` | add the Vaccines screen to `screens/` |
| `vaccines-state.md` | append a `pets.vaccines` state that nothing links to |
| `wire-vaccines.patch` | wire that state into the flow (`git apply`) |

They live outside `vet-clinic/screens/` on purpose: rule 8 rejects a screen
file that no state claims.
