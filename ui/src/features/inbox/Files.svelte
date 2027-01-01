<script lang="ts">
  import { host, type Mail, type MailFile } from "$lib/api";
  import { fileSize, t } from "$lib/i18n";
  import { holds } from "$lib/state/menu.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { sightOf, viewer } from "$lib/state/viewer.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { preview } from "$lib/ui/preview";
  import { features } from "$features";

  let { mail }: { mail: Mail } = $props();

  /** Larger pictures are only fetched when somebody opens them. */
  const PREVIEW_LIMIT = 10_000_000;

  async function save(files: MailFile[]) {
    try {
      for (const file of files) if (!(await host().saveFile(mail.id, file))) return;
      const one = files.length === 1 ? files[0]! : null;
      if (!one) notices.say(t("files.saved_all", { n: files.length }));
      // What Parcel can show itself can be looked at from the message as well.
      else if (sightOf(one.mime, one.name) && !viewer.open)
        notices.offer(t("files.saved", { name: one.name }), t("files.view"), () => view(one));
      else if (opens(one)) notices.offer(t("files.saved", { name: one.name }), t("files.open"), () => void openOutside(one));
      else notices.say(t("files.saved", { name: one.name }));
    } catch (error) {
      notices.fail(error);
    }
  }

  /** A PDF opens in the app of the system for it. Nothing else does: a program from a stranger must not be one tap away. */
  const opens = (file: MailFile): boolean => Boolean(host().openFile) && (file.mime === "application/pdf" || /\.pdf$/i.test(file.name));

  async function openOutside(file: MailFile) {
    try {
      await host().openFile?.(mail.id, file);
    } catch (error) {
      notices.fail(error);
    }
  }

  const load = (file: MailFile) => () => host().readFile(mail.id, file);

  /** A picture or a text opens inside Parcel, everything else is saved. */
  function open(file: MailFile) {
    const sight = sightOf(file.mime, file.name);
    if (!sight) return void save([file]);
    view(file);
  }

  function view(file: MailFile) {
    const sight = sightOf(file.mime, file.name);
    if (sight) void viewer.show({ name: file.name, size: file.size, sight, load: load(file), save: () => save([file]) });
  }
</script>

{#each mail.files as file (file.part)}
  {const sight = $derived(sightOf(file.mime, file.name))}
  <button
    class="file"
    aria-label={sight ? t("files.view_name", { name: file.name }) : t("files.save_name", { name: file.name })}
    aria-haspopup={sight ? "dialog" : undefined}
    onclick={() => open(file)}
    {@attach holds(() => [
      [
        ...(sight ? [{ text: t("files.view"), icon: "show" as const, act: () => open(file) }] : []),
        ...(opens(file) ? [{ text: t("files.open"), icon: "show" as const, act: () => void openOutside(file) }] : []),
        { text: t("common.save"), icon: "download", act: () => save([file]) },
        ...(mail.files.length > 1
          ? [{ text: t("files.save_all", { n: mail.files.length }), icon: "archive" as const, act: () => save(mail.files) }]
          : []),
        ...features.flatMap((feature) => feature.fileMenu?.(mail, file) ?? []),
      ],
    ])}
  >
    {#if sight === "image"}
      <span class="fthumb">
        <Icon name="image" /><img alt="" draggable="false" {@attach preview(file.size <= PREVIEW_LIMIT ? load(file) : null)} />
      </span>
    {:else}
      <Icon name={file.kind === "image" ? "image" : "draft"} />
    {/if}
    <span><b dir="auto">{file.name}</b>{fileSize(file.size)}</span>
  </button>
{/each}
