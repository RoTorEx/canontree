export interface Pet {
  name: string;
  species: string;
  birthday?: string;
}

export function canSave(pet: Partial<Pet>): boolean {
  return Boolean(pet.name?.trim() && pet.species?.trim());
}
