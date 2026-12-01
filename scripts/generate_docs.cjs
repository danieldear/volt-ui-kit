#!/usr/bin/env node
/* Maintainer-only generator: Node 22+, marked 17.0.5. The live demo is an opt-in WASM/browser island; prose remains static.
 * Usage: NODE_PATH=<directory containing marked> node scripts/generate_docs.cjs EXPORT_DIR
 * EXPORT_DIR comes from catalog --export-docs NEW_DIRECTORY.
 */
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { marked } = require('marked');
const ROOT = path.resolve(__dirname, '..');
const DOCS = path.join(ROOT, 'docs');
const source = process.argv[2];
if (!source) throw new Error('Pass the Catalog export directory');
const catalog = JSON.parse(fs.readFileSync(path.join(source, 'catalog.json'), 'utf8'));
const escape = s => String(s).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const safeSlug = s => /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(s);
const slugify = s => s.toLowerCase().replace(/<[^>]+>/g, '').replace(/[^\p{L}\p{N}_\s-]/gu, '').trim().replace(/\s/g, '-');
const guideDefs = [
 ['getting-started','Getting started','Install the kit, create a project and open your first native window.'],
 ['building-uis','Building interfaces','State, typed callbacks, layout, layers and responsive composition.'],
 ['components','Component recipes','A practical overview of the Rust component builders.'],
 ['styling-and-themes','Styling and themes','Semantic colors, type, custom fonts, images, effects and motion.'],
 ['windows-and-rendering','Windows and rendering','Window chrome, GPU drawing, transparency and desktop blur.'],
 ['app-services','Application services','Background work, commands, files, menus, notifications and packaging.'],
 ['json-ui','Optional JSON frontend','Data-only declarations with behavior owned by your Rust application.'],
 ['architecture','Architecture','The frame pipeline, ownership, accessibility and resource boundaries.'],
 ['platform-support','Platform support','Capabilities and status across macOS, Windows, Linux, web, iOS and Android, with separate verification evidence.'],
 ['async-and-events','Async work and events','UI-thread ownership, background work, bounded queues, cancellation and callback delivery.'],
 ['web-prototype','WebAssembly prototype','Experimental Rust components in a browser canvas, with WebGPU and software presentation.'],
 ['android-prototype','Experimental Android','Reusable Android host, Rust-first APK template, native input and explicit device-validation limits.'],
 ['ios-prototype','Experimental iOS','Rust pages with UIKit navigation, scrolling, controls and keyboard; the iPhone gallery and device tests.'],
];
const files = [];
function write(name, content) {
 const target = path.join(DOCS, name); fs.mkdirSync(path.dirname(target), {recursive:true});fs.writeFileSync(target, content); files.push(name);
}
function localLink(href, guide=false) {
 const parts = href.split('#');
 const base = parts[0].replace(/^\.\//,'');
 if (/^(?:https:|mailto:|#)/.test(href)) return href;
 if (!base) return href;
 const clean = base.replace(/^\.\.\//,'');
 const found = guideDefs.find(([slug]) => `${slug}.md` === clean);
 if (found) return `../guides/${found[0]}.html${parts.length>1?'#'+parts.slice(1).join('#'):''}`;
 if (/^[a-zA-Z0-9_./-]+(?:#[\w-]+)?$/.test(href) && !href.startsWith('/')) {
  // Source links outside the published guide set stay on GitHub.
  const repoPath = path.posix.normalize((guide?'docs/':'')+href).replace(/^\.\.\//,'');
  return `https://github.com/danieldear/volt-ui-kit/blob/main/${repoPath}`;
 }
 throw new Error(`Unsupported guide link: ${href}`);
}
const csp = "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; object-src 'none'";
const browserCsp = csp + "; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'";
const groups = ['Getting started','Components','Patterns'];
function navigation(active) {
 return `<div class="reference-nav"><a class="nav-overview${active==='all'?' current':''}" href="../reference/index.html"${active==='all'?' aria-current="page"':''}>All components &amp; patterns</a><div class="nav-group"><p>Guides</p>${guideDefs.map(([slug,title])=>`<a href="../guides/${slug}.html"${active==='guide-'+slug?' aria-current="page"':''}>${escape(title)}</a>`).join('')}</div>${groups.map(group=>`<div class="nav-group"><p>${group==='Getting started'?'Foundations':group}</p>${catalog.filter(p=>p.group===group).map(p=>`<a href="../reference/${p.slug}.html"${active===p.slug?' aria-current="page"':''}>${escape(p.title)}</a>`).join('')}</div>`).join('')}<a class="nav-source" href="https://github.com/danieldear/volt-ui-kit">Source on GitHub ↗</a></div>`;
}
function shell({title,summary,active,body,toc=[]}) {
 return `<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="description" content="${escape(summary)}"><meta name="color-scheme" content="light dark"><meta name="referrer" content="strict-origin-when-cross-origin"><meta http-equiv="Content-Security-Policy" content="${active.startsWith('guide-')?csp:browserCsp}"><title>${escape(title)} — Volt UI Kit</title><link rel="icon" href="../assets/favicon.svg" type="image/svg+xml"><link rel="preload" href="../assets/fonts/bricolage-grotesque.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="../assets/site.css"><link rel="stylesheet" href="../assets/reference.css">${active.startsWith('guide-')?'':'<script type="module" src="../live/catalog-previews.js"></script>'}</head><body class="reference-page"><a class="skip" href="#main">Skip to content</a><header class="topbar"><div class="topbar-inner topbar-wide"><a class="brand" href="../index.html" aria-label="Volt UI Kit home"><svg class="brand-mark" viewBox="0 0 24 24" aria-hidden="true"><rect width="24" height="24" rx="6" fill="currentColor"/><path d="M13.5 4 7 13.5h4.5l-1 6.5 6.5-9.5h-4.5z" fill="#fff"/></svg><span class="brand-name">Volt UI Kit</span><span class="brand-version">0.6</span></a><nav class="topnav" aria-label="Main navigation"><a href="../reference/index.html"${active.startsWith('guide-')?'':' aria-current="page"'}>Components</a><a href="../live/index.html">Live demo</a><a href="../guides/getting-started.html"${active.startsWith('guide-')?' aria-current="page"':''}>Guides</a><a class="topnav-wide" href="https://github.com/danieldear/volt-ui-kit/tree/main/examples">Examples <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 17 17 7M7 7h10v10"/></svg></a><a href="https://github.com/danieldear/volt-ui-kit">GitHub <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 17 17 7M7 7h10v10"/></svg></a></nav><a class="cta cta-filled cta-small" href="../guides/getting-started.html">Get started</a></div></header><div class="reference-layout"><aside class="reference-sidebar" aria-label="Documentation navigation">${navigation(active)}</aside><details class="mobile-doc-nav"><summary>Browse documentation</summary>${navigation(active)}</details><main id="main" class="reference-main"><div class="reference-breadcrumb"><a href="../index.html">Docs</a><span aria-hidden="true">/</span>${escape(title)}</div>${body}<footer class="reference-footer">Built with Rust. Documented with the source.<a href="https://github.com/danieldear/volt-ui-kit/blob/main/docs/third-party.md">Licenses &amp; credits</a></footer></main><aside class="reference-toc" aria-label="On this page"><p>On this page</p>${toc.map(([id,label])=>`<a href="#${id}">${escape(label)}</a>`).join('')}<div class="toc-note">Prose stays static. The Catalog declarations render live in WASM. Native-only OS services require the native app.</div></aside></div></body></html>\n`;
}
function codeBlock(code, label='Rust declaration') {
 return `<div class="reference-code"><div>${escape(label)}<span>Source</span></div><pre tabindex="0" role="region" aria-label="${escape(label)}"><code>${escape(code)}</code></pre></div>`;
}
function sourceNote(section) {
 if(section.code.includes('pub fn main()')) {
  return `<p class="snippet-note">Complete native Rust program. Run from the repository: <code>cargo run --locked --features native --example samples -- ${escape(section.id)}</code>. <a href="https://github.com/danieldear/volt-ui-kit/tree/main/examples/catalog/samples">View the recipe source</a>. When copying, see <a href="../guides/components.html#runnable-recipes">dependency setup and variant flags</a>.</p>`;
 }
 return '<p class="snippet-note">Catalog excerpt: names such as <code>app</code>, callbacks and helper functions belong to the example. <a href="https://github.com/danieldear/volt-ui-kit/tree/main/examples/catalog">View the complete source</a> or start with the <a href="../guides/getting-started.html#your-first-window">runnable app guide</a>.</p>';
}
function livePreview(page, section, height=320, directory=false, width=0) {
 return `<div class="volt-preview" data-volt-page="${escape(page)}" data-volt-section="${escape(section)}" data-volt-height="${Math.max(160,Math.min(760,Number(height)))}"${width?` data-volt-width="${Number(width)}"`:''}${directory?' data-volt-mode="directory"':''}><div class="volt-root"><canvas aria-hidden="true"></canvas><div class="volt-semantics" aria-label="Live ${escape(page)} preview"></div></div><p class="volt-status" role="status">Rust preview loads when visible…</p><noscript><p class="live-note">Live previews require JavaScript and WebAssembly. The Rust source and API notes remain available below.</p></noscript></div>`;
}
function preview(s, title, eager=false, page='') {
 return `<figure class="component-capture">${livePreview(page,s.id,s.height)}<figcaption>Original Rust Catalog · live rendering <a href="../live/index.html?catalog=${page}&amp;section=${s.id}">Open live ↗</a></figcaption></figure>`;
}
const totalSections = catalog.reduce((n,p)=>n+p.sections.length,0);
for (const p of catalog) {
 if (!safeSlug(p.slug)) throw new Error('Unsafe page slug');
 for (const s of p.sections) {
  if (!safeSlug(s.id) || !/^[a-z0-9-]+\.png$/.test(s.image)) throw new Error('Unsafe section or image name');

 }
 const previous=catalog[catalog.indexOf(p)-1],next=catalog[catalog.indexOf(p)+1];
 let body=`<div class="reference-title"><p>${escape(p.group==='Getting started'?'Foundation':p.group)}</p><h1>${escape(p.title)}</h1><div class="reference-description">${escape(p.summary)}</div></div><div class="reference-callout"><strong>Your state. Rust callbacks.</strong><p>The previews below run the original Catalog declarations and Rust callbacks in WebAssembly. Native-only OS services are identified explicitly; this is not a simulation of desktop permissions or blur.</p></div>`;
 body+=p.sections.map((s,i)=>`<section class="reference-section" id="${s.id}"><div class="section-title"><h2>${escape(s.title)}</h2><span>${String(i+1).padStart(2,'0')} / ${String(p.sections.length).padStart(2,'0')}</span></div><p class="section-description">${escape(s.note)}</p>${preview(s,s.title,i===0,p.slug)}<details class="usage-source"${i===0?' open':''}><summary>How to use <span>Rust source</span></summary>${codeBlock(s.code)}${sourceNote(s)}</details></section>`).join('');
 if(!p.sections.length)body+=`<section class="reference-section" id="first-window"><h2>Start with a native window</h2><p>Compose Rust builders in a view function, connect typed callbacks, and let the native host handle layout, drawing and input.</p><a class="button button-primary" href="../guides/getting-started.html">Build your first application</a></section>`;
 body+=`<section class="reference-section" id="native-catalog"><h2>Try it in the native Catalog</h2><p>From the repository root. The browser previews cover shared components; run the native Catalog for OS integrations and native platform acceptance.</p>${codeBlock(`cargo run --release --locked \\\n    --features native-gpu,native-desktop \\\n    --example catalog -- --page ${p.slug}`,'Terminal')}</section>`;
 if(p.api.length)body+=`<section class="reference-section" id="api"><h2>API reference</h2><p>Properties and behavior documented by this Catalog page.</p><div class="table-scroll" tabindex="0" role="region" aria-label="${escape(p.title)} API"><table><thead><tr><th scope="col">API</th><th scope="col">Behavior</th></tr></thead><tbody>${p.api.map(([name,note])=>`<tr><th scope="row"><code>${escape(name)}</code></th><td>${escape(note)}</td></tr>`).join('')}</tbody></table></div></section>`;
 body+=`<nav class="reference-pagination" aria-label="Adjacent pages">${previous?`<a href="${previous.slug}.html"><small>Previous</small>${escape(previous.title)}</a>`:'<span></span>'}${next?`<a href="${next.slug}.html"><small>Next</small>${escape(next.title)}</a>`:''}</nav>`;
 write(`reference/${p.slug}.html`,shell({title:p.title,summary:p.summary,active:p.slug,body,toc:[...p.sections.map(s=>[s.id,s.title]),['native-catalog','Run the Catalog'],...(p.api.length?[['api','API reference']]:[])]}));
}
let listing=`<div class="reference-title index-title"><p>The component library</p><h1>The pieces.<br>Your interface.</h1><div class="reference-description">Explore the toolkit from its foundations to complete application patterns. Every example pairs a Volt-rendered preview with the Rust that defines it.</div><div class="library-stats"><span><strong>${catalog.filter(p=>p.group==='Components').length}</strong> Components</span><span><strong>${catalog.filter(p=>p.group==='Patterns').length}</strong> App patterns</span><span><strong>${totalSections}</strong> Rendered examples</span><span><strong>Rust</strong> State &amp; callbacks</span></div></div><figure class="catalog-showcase">${livePreview('dashboard','dashboard',680,false,1200)}<figcaption>The Catalog app shows every component working, and these pages mirror it. This is its dashboard, running live. Run the whole app from a checkout of the repository: <code>./scripts/run_catalog.sh</code></figcaption></figure><div class="index-jump">${groups.map(g=>`<a href="#group-${slugify(g)}">${g==='Getting started'?'Foundations':g}</a>`).join('')}</div>`;
for(const group of groups)listing+=`<section class="reference-section" id="group-${slugify(group)}"><h2>${group==='Getting started'?'Foundations':group}</h2><div class="component-directory">${catalog.filter(p=>p.group===group).map(p=>`<article class="directory-item">${p.sections.length?livePreview(p.slug,p.sections[0].id,165,true):`<div class="directory-type" aria-hidden="true">Hello,<br>native.</div>`}<a href="${p.slug}.html" class="directory-copy"><h3>${escape(p.title)} <span aria-hidden="true">↗</span></h3><p>${escape(p.summary)}</p><small>${p.sections.length} ${p.sections.length===1?'example':'examples'}</small></a></article>`).join('')}</div></section>`;
write('reference/index.html',shell({title:'Components',summary:'All Volt UI Kit components, source-backed examples and native application patterns.',active:'all',body:listing,toc:groups.map(g=>['group-'+slugify(g),g==='Getting started'?'Foundations':g])}));
for(const [slug,title,summary] of guideDefs){
 const toc=[], counts=new Map();
 const renderer=new marked.Renderer();
 renderer.html=token=>escape(token.text); // Repository Markdown cannot inject active HTML.
 renderer.heading=function(token){const text=this.parser.parseInline(token.tokens);const stem=slugify(token.text);const count=counts.get(stem)||0;counts.set(stem,count+1);const id=stem+(count?'-'+count:'');if(token.depth>1&&token.depth<4)toc.push([id,token.text.replace(/`/g,'')]);return `<h${token.depth} id="${id}">${text}</h${token.depth}>\n`;};
 renderer.link=function(token){return `<a href="${escape(localLink(token.href,true))}">${this.parser.parseInline(token.tokens)}</a>`;};
 renderer.image=token=>`<a href="${escape(localLink(token.href,true))}">${escape(token.text)}</a>`;
 renderer.code=token=>codeBlock(token.text.split('\n').filter(l=>!l.startsWith('# ')).map(l=>l.startsWith('## ')?l.slice(1):l).join('\n'),token.lang?.split(',')[0]||'Code');
 renderer.table=function(token){const row=(cells,tag)=>'<tr>'+cells.map(c=>`<${tag}${tag==='th'?' scope="col"':''}>${this.parser.parseInline(c.tokens)}</${tag}>`).join('')+'</tr>';return `<div class="table-scroll" tabindex="0" role="region" aria-label="Guide table"><table><thead>${row(token.header,'th')}</thead><tbody>${token.rows.map(r=>row(r,'td')).join('')}</tbody></table></div>`;};
 const markdown=fs.readFileSync(path.join(DOCS,slug+'.md'),'utf8').replace(/^# [^\n]+\n/,'');
 const content=marked.parse(markdown,{renderer,gfm:true});
 const body=`<div class="reference-title"><p>Guide</p><h1>${escape(title)}</h1><div class="reference-description">${escape(summary)}</div></div><article class="guide-article">${content}</article><div class="guide-source-link"><a href="https://github.com/danieldear/volt-ui-kit/blob/main/docs/${slug}.md">Edit this guide on GitHub ↗</a></div>`;
 write(`guides/${slug}.html`,shell({title,summary,active:'guide-'+slug,body,toc}));
}
write('assets/catalog-data.json',JSON.stringify(catalog,null,2)+'\n');
fs.writeFileSync(path.join(DOCS,'site-manifest.json'),JSON.stringify(files.sort(),null,2)+'\n');
console.log(`Generated ${catalog.length} Catalog pages, ${guideDefs.length} guides and ${totalSections} live Rust previews.`);
