---
scope: account
owns_code:
  - src/account.ts
---

# Sign In With an Email Code

## Law: `account.email-code`
- **Title:** Sign in with a one-time email code
- **Rules:**
  - There are no passwords. Signing in sends a 6-digit code to the owner's email.
  - A code works once and expires after 10 minutes.

## State: `account.email`
- **Title:** Enter your email
- **Status:** `active`
- **Screens:** `account-email`
- **Laws:** `account.email-code`, `app.one-thing-per-screen`
- **User sees:** One email field and a "Send code" button.
- **Rules:**
  - The same screen is used for new and returning owners.
- **Transitions:**
  - `tap Send code` -> `account.code` : email the code and ask for it

## State: `account.code`
- **Title:** Enter the code from the email
- **Status:** `active`
- **Screens:** `account-code`
- **Laws:** `account.email-code`, `app.one-thing-per-screen`
- **User sees:** Six boxes for the code and a "Confirm" button.
- **Rules:**
  - A wrong or expired code keeps the owner on this screen with a short message.
- **Transitions:**
  - `tap Confirm` `[code is correct]` -> `pets.list` : sign the owner in
  - `tap Use another email` -> `account.email` : go back and change the email
