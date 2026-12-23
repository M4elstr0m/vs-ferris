# The website

`pages/` are the hand written pages, `SUMMARY.md` the contents, and `build.py` the build. The guide pages come from `docs/guide.md`, and the tutorials include code from `examples/`.

```bash
cargo install mdbook
```

```bash
just site
```

The result is in `target/site-out`. To put it in the `gh-pages` worktree at `target/site`, ready to commit and push there:

```bash
just site-publish
```

## Going live

GitHub Pages does not serve a private repository on a free account. Once the repository is public: Settings, then Pages, "Deploy from a branch", branch `gh-pages`, folder `/ (root)`, Save. The site is then at <https://m4elstr0m.github.io/vs-ferris/>.
