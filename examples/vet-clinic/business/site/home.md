---
scope: site
owns_code:
  - src/site.ts
---

# Public Site

## State: `site.home`
- **Title:** Clinic home page
- **Status:** `active`
- **Screens:** `site-home`
- **Laws:** `app.one-thing-per-screen`
- **User sees:** The clinic name, today's opening hours, and a "Sign in with email" button.
- **Rules:**
  - Opening hours are shown for today only.
- **Transitions:**
  - `tap Sign in with email` -> `account.email` : start signing in
