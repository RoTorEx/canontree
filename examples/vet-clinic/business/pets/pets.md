---
scope: pets
owns_code:
  - src/pets.ts
---

# The Owner's Pets

## Law: `pets.required-fields`
- **Title:** A pet needs a name and a species
- **Rules:**
  - A pet cannot be saved without a name and a species. The birthday is optional.

## State: `pets.list`
- **Title:** Your pets
- **Status:** `active`
- **Screens:** `pets-list`
- **Laws:** `app.one-thing-per-screen`
- **User sees:** The owner's pets, or a short hint when there are none, and an "Add a pet" button.
- **Rules:**
  - Pets are listed in the order they were added.
- **Transitions:**
  - `tap Add a pet` -> `pets.add` : open the registration form
  - `tap Sign out` -> `site.home` : sign out and return to the home page

## State: `pets.add`
- **Title:** Register a pet
- **Status:** `active`
- **Screens:** `pets-add`
- **Laws:** `pets.required-fields`, `app.one-thing-per-screen`
- **User sees:** Name, species, and birthday fields, and a "Save" button.
- **Rules:**
  - The species field starts on Dog.
- **Transitions:**
  - `tap Save` `[name and species filled in]` -> `pets.list` : save the pet and show it in the list
  - `tap Cancel` -> `pets.list` : leave without saving
