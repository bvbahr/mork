// Standing negative check for content/tsconfig.json: both `process` and `fetch` must fail the
// typecheck so a regression in `types` or `lib` cannot go unseen.
void process;
void fetch;
