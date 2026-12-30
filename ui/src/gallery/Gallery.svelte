<!-- Every icon at 400 % and at 100 %, with its movements. For people who draw icons, not a part of the app. `npm run demo`, then /icons.html -->
<script lang="ts">
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { ICONS, type IconName } from "$lib/ui/icons";
  import { time } from "$lib/ui/motion/live";
  import Segments from "$lib/ui/Segments.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import Swap from "$lib/ui/Swap.svelte";

  const names = Object.keys(ICONS) as IconName[];
  const changes: [IconName, IconName][] = [
    ["show", "hide"],
    ["dense", "roomy"],
    ["max", "restore"],
    ["archive", "inbox"],
  ];
  const changed = $state(changes.map(() => false));

  let starred = $state(false);
  let speed = $state<"1" | "0.4" | "0.12">("1");
  let theme = $state<"light" | "dark">("light");
  let dir = $state<"ltr" | "rtl">("ltr");

  $effect(() => {
    time.speed = Number(speed);
  });
</script>

<div class="app" data-theme={theme} data-layout="desktop" data-density="spacious" {dir}>
  <main class="scroll">
    <header>
      <Segments
        label="Speed"
        value={speed}
        options={[
          { id: "1", name: "Normal" },
          { id: "0.4", name: "Slow" },
          { id: "0.12", name: "Very slow" },
        ]}
        onchange={(id) => (speed = id)}
      />
      <Segments
        label="Theme"
        value={theme}
        options={[
          { id: "light", name: "Light", icon: "sun" },
          { id: "dark", name: "Dark", icon: "moon" },
        ]}
        onchange={(id) => (theme = id)}
      />
      <Segments
        label="Direction"
        value={dir}
        options={[
          { id: "ltr", name: "Left to right" },
          { id: "rtl", name: "Right to left" },
        ]}
        onchange={(id) => (dir = id)}
      />
    </header>
    <ul>
      {#each names as name (name)}
        <li><button class="panel"><Icon {name} /><span><Icon {name} />{name}</span></button></li>
      {/each}
      <li>
        <button class="panel" onclick={() => (starred = !starred)}><Icon name="star" on={starred} /><span>star, on and off</span></button>
      </li>
      {#each changes as [off, on], n (off)}
        <li>
          <button class="panel" onclick={() => (changed[n] = !changed[n])}>
            <Swap {off} {on} active={changed[n]!} /><span>{off}, {on}</span>
          </button>
        </li>
      {/each}
      <li><span class="panel"><Spinner /><span>Spinner</span></span></li>
    </ul>
    <p>
      <IconButton icon="star" label="Star" active={starred} onclick={() => (starred = !starred)} />
      <IconButton icon="bin" label="Delete" danger />
      <IconButton icon="more" label="More" size="sm" />
    </p>
  </main>
</div>

<style>
  main {
    padding: var(--s6);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s4);
    margin-bottom: var(--s6);
  }
  header :global(.seg) {
    min-width: 280px;
    margin: 0;
  }
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(152px, 1fr));
    gap: var(--s3);
    padding: 0;
    list-style: none;
  }
  .panel {
    display: grid;
    justify-items: center;
    gap: var(--s4);
    width: 100%;
    padding: var(--s6) var(--s2) var(--s4);
  }
  .panel > :global(.ic) {
    width: 88px;
    height: 88px;
  }
  .panel > span {
    display: flex;
    align-items: center;
    gap: var(--s2);
    color: var(--ink2);
    font-size: var(--t-sm);
  }
  p {
    margin-top: var(--s6);
  }
</style>
