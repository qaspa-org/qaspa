type PageMeta = { title: string } | { name: string; content: string };

const DEFAULT_DESCRIPTION = "Explore Qaspa blocks, transactions and network statistics.";

/** Keep search and social previews in sync with the active route's metadata. */
export function withSocialMeta(tags: PageMeta[]) {
  const title = tags.find((tag) => "title" in tag);
  const description = tags.find((tag) => "name" in tag && tag.name === "description");
  return [
    ...tags,
    { property: "og:title", content: title && "title" in title ? title.title : "Qaspa Explorer" },
    { property: "og:description", content: description && "content" in description ? description.content : DEFAULT_DESCRIPTION },
  ];
}
