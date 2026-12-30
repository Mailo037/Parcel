/** Up to two capitals for a name or an address: "Kiln & Co." gives KC, "tomas@x.example" gives T. */
export function initials(name: string): string {
  const words = name.split(/[\s&@.,_-]+/u).filter((word) => /^[\p{L}\p{N}]/u.test(word));
  const picked = name.includes("@") ? words.slice(0, 1) : words.slice(0, 2);
  return picked.map((word) => Array.from(word)[0]!.toLocaleUpperCase()).join("") || "?";
}

/** Splits an address so that a line break falls behind the @. */
export function splitAddress(address: string): [string, string] {
  const at = address.lastIndexOf("@") + 1;
  return [address.slice(0, at), address.slice(at)];
}
