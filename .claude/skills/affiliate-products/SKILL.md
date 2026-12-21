---
name: affiliate-products
description: Add affiliate products (Amazon first) to a RustCut video - menswear and womenswear, drinkware and barware, home décor - with tracking-ID links, AI placement of a product in a shot (worn, held or in the scene), "Shop the look" cards when it's on screen, a "Featured in this video" end-card grid, the YouTube description block with the required disclosure, a pinned comment and the Shorts line. Use when the user asks for affiliate links, product placement, shoppable videos, "shop the look", Amazon links in a video, or monetising a video with products.
---

# Affiliate products in a video

The channel earns a commission when viewers buy through its links. RustCut keeps a product list per project (**🛍 Products & affiliate links**, in the Edit menu) and builds everything else from it. Only placing a product in a shot costs money.

## Rules (always)
- **Ask before spending.** `place_product` always starts with `dry_run: true`. Quote the estimate, draw the still (`still_only`), show it next to the product photo, and only then animate.
- **The disclosure is required**: *"As an Amazon Associate I earn from qualifying purchases."* It goes in the description's first lines (RustCut puts it there and blocks the upload without it). If the user talks about a product in the video, they should say they earn from the links.
- **No prices** anywhere. Amazon only allows prices from its own product API.
- **Never fetch or scrape Amazon pages**, and never reuse Amazon's product photos. The photo is the user's own or the brand's image.
- **Placed products have no logos or readable text.** They copy the real product's shape, colour and material; the on-screen card names the product with its real photo.
- **Alcohol:** affiliate programmes need 21+ audiences, and YouTube limits alcohol promotion. Link the **glassware, barware, ice buckets** in a champagne scene, not the drink.
- **Paid by a brand** (not just affiliate): mark the product Paid. That ticks "Includes paid promotion" on upload.
- The user signs up for Associates and gets links themselves. Never handle their Amazon login. New accounts must make 3 sales in 180 days or they close; remind them when relevant.
- Prices in this skill are in ¢ (never a dollar sign followed by a digit).

## 1. Settings (once, free)
- `affiliate_settings {amazon_tag: "yourname-20"}`: the tracking ID from Associates Central. It's saved for every project.
- Links: the product page URL is fine (RustCut cleans it to `amazon.com/dp/<ASIN>?tag=<tag>`). An `amzn.to` link from SiteStripe is kept as it is.

## 2. Choose the products (free)
Read the treatment (`theme.txt`) and the cut. Good picks are things already on screen or easy to add:

| Category | Examples | How it goes into a shot |
|---|---|---|
| Menswear / womenswear | the silk shirt, velvet jacket, dress, shoes, watch, jewellery | worn |
| Drinkware & barware | champagne coupes, an ice bucket, a decanter | held, or on a table |
| Home décor | a vase, candles, a throw, a lamp | placed in the scene |

Two to six products per video. Suggest them as a table (product, the moment, the clip), and let the user supply the links and photos.

## 3. Add them (free)
```
products {action: "add", name: "Crystal champagne coupes", category: "drinkware", link: "<amazon link>", photo: "<path>", appearance: {clip_id: 597}}
```
- `appearance` is a clip (it follows the clip when it moves) or `{start, end}` in seconds. Add more appearances with `action: "update"`.
- `products {}` lists everything with its on-screen spans and warnings (no tag, no photo, not on screen).

## 4. Place a product in a shot (paid, ask first)
1. `place_product {clip_id, product_id, dry_run: true}`: the prompt, the mode (wear / hold / place, guessed from the category), who wears or holds it, and the estimate (≈ 7¢ still + ≈ 9–22¢ to animate 4 s at 480p).
2. On a yes: `place_product {…, still_only: true}`. Show the still beside the product photo. Check the shape, colour and size, that no logo or text appeared, and that the face and wardrobe stayed the same.
3. Then `place_product {…, still: "<path>"}` animates it at 480p (the default), swaps the clip in (rollback keeps the old one) and records the clip as an appearance.
- `edit_current: false` redraws the scene from its prompt instead of editing the current frame. Use it when the product needs a different framing.

## 5. Cards and the end grid (free)
- `product_cards {}`: a "Shop the look" card at the lower right from 0.5 s into each appearance, up to 4 s, with a slide and fade, in the brand kit's colours. Running it again rebuilds them.
- `product_cards {end_grid: true, end_seconds: 10}`: "Featured in this video" on the left of the last seconds, so YouTube's end-screen elements fit on the right. If the outro card has a centred title, the grid covers part of it; offer a shorter grid or a later start.
- `render_frame` at a card's start + 1 s and in the end grid to check they're clear of the lyrics.
- `product_cards {remove: true}` takes them all out.

## 6. Description, pinned comment, Shorts (free)
- In the app: **▶ Upload to YouTube → 🛍 Products → Insert product links**. With MCP: `affiliate_description {description: "<current description>"}` returns it with the disclosure on top and "🛍 Featured in this video" (timestamps and links) after the intro, plus any blocking problems.
- `pinned_comment`: the user posts it under the video and pins it (YouTube's API can't).
- Shorts: links in Shorts descriptions aren't clickable. Use the Shorts line (*"🛍 Shop the look: links in the full video's description"*) in the caption, and the **🖼 Shorts banner** strip in the Shorts layout. Set each Short's Related video to the full video in Studio.

## Report
Cover:
- the products, with where each appears;
- what was placed, the cost, and the still check;
- the cards and the end grid (with a frame check);
- the description block and pinned comment to copy;
- any warnings (no tag, no photo, a paid product).
