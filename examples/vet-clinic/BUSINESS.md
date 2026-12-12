# Vet Clinic — Product Truth Router

A made-up vet clinic website, kept deliberately tiny. It is the example that
ships with **CanonTree** (`canontree --root examples/vet-clinic`): a visitor
opens the site, signs in with an email code, and registers their dog.

## Law: `app.one-thing-per-screen`
- **Title:** One thing per screen
- **Rules:**
  - Every screen asks for one thing and has exactly one primary button.

## State: `app.launch`
- **Title:** Open the clinic website
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `app.one-thing-per-screen`
- **User sees:** The site loads and decides where the visitor goes first.
- **Rules:**
  - Nobody needs an account to see the opening hours.
- **Transitions:**
  - `system` `[not signed in]` -> `site.home` : show the public home page
  - `system` `[already signed in]` -> `pets.list` : go straight to the owner's pets
