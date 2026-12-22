# The vs-ferris website

Plain HTML and CSS, served as they are. There is no build step and no CI of ours.

## Publishing it

GitHub Pages does not serve a private repository on a free account. Once the repository is public:

1. Settings, then Pages.
2. Source: "Deploy from a branch".
3. Branch `gh-pages`, folder `/ (root)`, then Save.

The site is then at `https://m4elstr0m.github.io/vs-ferris/`. GitHub copies the branch to its servers with a workflow of its own; nothing needs to be added here.

## Looking at it now

```bash
python3 -m http.server --bind 127.0.0.1 8080
```

Then open http://127.0.0.1:8080.
