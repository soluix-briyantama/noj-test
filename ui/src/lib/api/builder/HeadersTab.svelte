<script lang="ts">
  import KeyValueEditor from './KeyValueEditor.svelte';
  import { IANA_HEADERS, getHeaderValueSuggestions, type KeyValueRow } from './types';

  interface Props {
    headers: readonly KeyValueRow[];
    onChange: (headers: KeyValueRow[]) => void;
  }

  let { headers, onChange }: Props = $props();
</script>

<KeyValueEditor
  rows={headers}
  {onChange}
  keyPlaceholder="Header"
  valuePlaceholder="Value"
  descriptionPlaceholder="Description"
  addLabel="Add header"
  keySuggestions={IANA_HEADERS}
  getValueSuggestions={getHeaderValueSuggestions}
  listIdPrefix="headers"
  testId="headers-tab"
/>
