export const ITEM = {
  id: 1,
  seriesId: 5,
  title: "Show Title",
  year: 2020,
  status: "continuing",
  monitored: true,
  seriesType: "standard",
  network: "NET",
  qualityProfileId: 4,
  path: "/tv/Show",
  rootFolderPath: "/tv",
  tvdbId: 1,
  imdbId: "tt1",
  runtime: 45,
  overview: "long text",
  tags: [1, 2],
  nextAiring: "2026-09-01T00:00:00Z",
  seasons: [
    { seasonNumber: 0, monitored: false },
    { seasonNumber: 1, monitored: true },
    { seasonNumber: 2, monitored: true },
  ],
  statistics: {
    seasonCount: 2,
    episodeFileCount: 10,
    episodeCount: 12,
    totalEpisodeCount: 14,
    sizeOnDisk: 12345,
    percentOfEpisodes: 83.3,
  },
  seasonNumber: 1,
  episodeNumber: 2,
  absoluteEpisodeNumber: null,
  airDateUtc: "2026-09-01T00:00:00Z",
  hasFile: false,
  episodeFileId: 0,
  finaleType: "season",
  series: { id: 5, title: "Series T" },
  guid: "g-1",
  indexer: "Idx",
  indexerId: 2,
  protocol: "torrent",
  quality: { quality: { id: 9, name: "WEBDL-1080p" }, revision: { version: 1 } },
  languages: [{ id: 1, name: "English" }, { id: 2 }],
  customFormatScore: 10,
  size: 1000,
  ageHours: 3.5,
  publishDate: "2026-09-01",
  seeders: 5,
  leechers: 1,
  episodeNumbers: [1, 2],
  fullSeason: false,
  approved: true,
  rejected: true,
  rejections: ["size"],
  downloadAllowed: true,
  releaseWeight: 1,
  name: "Item Name",
  commandName: "RSS Sync",
  queued: "q",
  started: "s",
  ended: "e",
  duration: "d",
  trigger: "manual",
  message: "m",
  exception: null,
  upgradeAllowed: true,
  cutoff: 9,
  minFormatScore: 0,
  cutoffFormatScore: 0,
  items: [
    { allowed: true, quality: { id: 9, name: "WEBDL-1080p" } },
    { allowed: false, quality: { name: "SDTV" } },
    { allowed: true, name: "HD Group" },
    { allowed: true },
  ],
  implementation: "Newznab",
  implementationName: "Newznab",
  configContract: "NewznabSettings",
  infoLink: "https://wiki.example/x",
  fields: [
    { name: "baseUrl", value: "https://api.example.info", privacy: "normal" },
    { name: "apiKey", value: "secret-key-1", privacy: "apiKey" },
    { name: "username", value: "bob", privacy: "userName" },
    { name: "passkey", value: "pass-key" },
    { name: "cookie", value: "uid=1", privacy: "normal" },
    { name: "feedUrl", value: "https://u:p@tracker.example/rss?apikey=qs-key&t=tv" },
    { name: "categories", value: [5030, 5040], privacy: "normal" },
    { name: "empty", privacy: "normal" },
    { name: "emptySecret", value: "", privacy: "password" },
    { name: "n", value: 5 },
  ],
  presets: [{ name: "P", fields: [{ name: "apiKey", value: "x" }] }],
  apiKey: "0123456789abcdef",
  password: "hunter2",
  passwordConfirmation: "",
  port: 8989,
  applicationUrl: "https://user:pw@media.example.com/sonarr",
  url: "http://a:b@host/path?token=abc&x=1",
  accessible: true,
  freeSpace: 99,
  unmappedFolders: [{ name: "a" }, { name: "b" }],
  renameEpisodes: true,
  singleEpisodeExample: "x",
  label: "anime",
};

export const REPLIES = {
  array: { body: [ITEM, { ...ITEM, id: 2, tvdbId: 2, monitored: false, hasFile: true, rejected: false, episodeFileId: 7, absoluteEpisodeNumber: 3, title: "Other" }] },
  paged: { body: { page: 1, pageSize: 10, totalRecords: 1, records: [ITEM] } },
  object: { body: ITEM },
  empty_array: { body: [] },
  empty_object: { body: {} },
  null: { body: null },
  text: { raw: "plain text", headers: { "Content-Type": "text/plain" } },
  no_type: { raw: "no type", headers: {} },
  json_empty: { raw: "", headers: { "Content-Type": "application/json" } },
  no_content: { status: 204 },
  error_json: { status: 400, body: [{ errorMessage: "failed: http://prowlarr:9696/4/api?t=tvsearch&apikey=88ef17&offset=0 echo parity-key" }] },
  error_text: { status: 500, raw: "boom http://u:p@host/x?token=abc", headers: { "Content-Type": "text/plain" } },
  not_found: { status: 404, raw: "not found", headers: {} },
  array_with_null: { body: [null] },
  array_with_primitives: { body: [1, "a", true, [1]] },
  array_with_bare: { body: [{}] },
  length_object: { body: { length: 3 } },
  number: { body: 5 },
  string_json: { body: "str" },
  bad_json: { raw: "{not json", headers: { "Content-Type": "application/json" } },
  redirect: { status: 302, headers: { Location: "http://127.0.0.1:1/elsewhere" }, raw: "" },
};

const sample = (prop, name) => {
  if (prop.enum) return prop.enum[0];
  if (prop.pattern) return "sonarr.txt";
  switch (prop.type) {
    case "string":
      return name === "date" ? "2026-09-01" : "x";
    case "integer":
    case "number":
      return 1;
    case "boolean":
      return true;
    case "array":
      return [sample(prop.items ?? {}, name)];
    case "object":
      return { id: 1, name: "n", fields: [{ name: "apiKey", value: "k" }] };
    default:
      return "x";
  }
};

export function argSets(tool) {
  const props = tool.inputSchema.properties ?? {};
  const required = new Set(tool.inputSchema.required ?? []);
  const minimal = {};
  const full = {};
  for (const [name, prop] of Object.entries(props)) {
    const value = sample(prop, name);
    full[name] = value;
    if (required.has(name)) minimal[name] = value;
  }
  const flipped = {};
  for (const [name, prop] of Object.entries(props)) {
    if (prop.type === "boolean") flipped[name] = false;
    else flipped[name] = full[name];
  }
  return [
    ["minimal", minimal],
    ["full", full],
    ["flags-off", flipped],
  ];
}
