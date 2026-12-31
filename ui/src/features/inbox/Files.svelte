<script lang="ts">
  import { host, type Mail, type MailFile } from "$lib/api";
  import { fileSize, t } from "$lib/i18n";
  import { holds } from "$lib/state/menu.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { features } from "$features";

  let { mail }: { mail: Mail } = $props();

  async function save(files: MailFile[]) {
    try {
      for (const file of files) await host().saveFile(mail.id, file);
      notices.say(files.length === 1 ? t("files.saved", { name: files[0]!.name }) : t("files.saved_all", { n: files.length }));
    } catch (error) {
      notices.fail(error);
    }
  }
</script>

{#each mail.files as file (file.part)}
  <button
    class="file"
    aria-label={t("files.save_name", { name: file.name })}
    onclick={() => save([file])}
    {@attach holds(() => [
      [
        { text: t("common.save"), icon: "download", act: () => save([file]) },
        ...(mail.files.length > 1
          ? [{ text: t("files.save_all", { n: mail.files.length }), icon: "archive" as const, act: () => save(mail.files) }]
          : []),
        ...features.flatMap((feature) => feature.fileMenu?.(mail, file) ?? []),
      ],
    ])}
  >
    <Icon name={file.kind === "image" ? "image" : "draft"} /><span><b dir="auto">{file.name}</b>{fileSize(file.size)}</span>
  </button>
{/each}
