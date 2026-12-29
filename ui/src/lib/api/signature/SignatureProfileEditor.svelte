<script lang="ts">
  import { t } from '../../i18n/i18n.svelte';
  import SignatureKeyInput from './SignatureKeyInput.svelte';
  import {
    COMPONENT_SOURCE_TYPES,
    DYNAMIC_VAR_TOKENS,
    HASH_ALGOS,
    RSA_HASH_ALGOS,
    TRANSFORM_STEP_TYPES,
    defaultComponentSource,
    defaultPlacement,
    defaultTransformStep,
    formatBodyJsonPath,
    parseBodyJsonPath,
    type ComponentSource,
    type ComponentSourceType,
    type HashAlgo,
    type HmacKeyEncoding,
    type NonceFormat,
    type RsaHashAlgo,
    type SecretRef,
    type SignatureAlgorithm,
    type SignatureAlgorithmType,
    type SignatureEncoding,
    type SignaturePlacement,
    type SignaturePlacementType,
    type SignatureProfileSpec,
    type SigningComponent,
    type TimestampFormat,
    type TrailingNewline,
    type TransformStep,
    type TransformStepType,
    type UrlEncodeMode,
  } from './types';

  interface Props {
    spec: SignatureProfileSpec;
    onChange: (next: SignatureProfileSpec) => void;
    variables?: string[];
    secretNames?: string[];
    rsaFingerprint?: string | null;
    disabled?: boolean;
    onOpenPemImport?: () => void;
  }

  let {
    spec,
    onChange,
    variables = [],
    secretNames = [],
    rsaFingerprint = null,
    disabled = false,
    onOpenPemImport,
  }: Props = $props();

  const varDatalistId = `sig-vars-${Math.random().toString(36).slice(2, 8)}`;

  let dragIndex = $state<number | null>(null);
  let newTransformTypes = $state<Record<number, TransformStepType>>({});

  const variableSuggestions = $derived([
    ...DYNAMIC_VAR_TOKENS,
    ...variables.map((v) => `{{${v}}}`),
  ]);

  function encodeSeparatorDisplay(sep: string): string {
    return sep.replace(/\r/g, '\\r').replace(/\n/g, '\\n').replace(/\t/g, '\\t');
  }

  function decodeSeparatorInput(raw: string): string {
    return raw.replace(/\\r/g, '\r').replace(/\\n/g, '\n').replace(/\\t/g, '\t');
  }

  function setAlgorithmType(nextType: SignatureAlgorithmType): void {
    if (nextType === spec.algorithm.type) return;
    let algorithm: SignatureAlgorithm;
    if (nextType === 'hmac') {
      algorithm = {
        type: 'hmac',
        hash: 'sha256',
        secret_ref: { name: 'signing_secret' },
        key_encoding: 'plainText',
      };
    } else if (nextType === 'rsaPkcs1v15') {
      algorithm = {
        type: 'rsaPkcs1v15',
        hash: 'sha256',
        private_key_ref: { name: 'rsa_private_key', scope: 'sig' },
      };
    } else {
      algorithm = {
        type: 'custom',
        hash: 'sha256',
        secret_ref: { name: 'signing_secret' },
        key_encoding: 'plainText',
      };
    }
    onChange({ ...spec, algorithm });
  }

  function updateSecretRef(nextRef: SecretRef): void {
    const alg = spec.algorithm;
    if (alg.type === 'hmac') {
      onChange({ ...spec, algorithm: { ...alg, secret_ref: nextRef } });
    } else if (alg.type === 'rsaPkcs1v15') {
      onChange({ ...spec, algorithm: { ...alg, private_key_ref: nextRef } });
    } else {
      onChange({
        ...spec,
        algorithm: { ...alg, secret_ref: nextRef.name.trim() ? nextRef : null },
      });
    }
  }

  function updateComponent(index: number, patch: Partial<SigningComponent>): void {
    const next = spec.components.map((c, i) => (i === index ? { ...c, ...patch } : c));
    onChange({ ...spec, components: next });
  }

  function addComponent(): void {
    onChange({
      ...spec,
      components: [
        ...spec.components,
        { label: `part_${spec.components.length + 1}`, source: { type: 'literal', value: '' }, transforms: [] },
      ],
    });
  }

  function removeComponent(index: number): void {
    onChange({
      ...spec,
      components: spec.components.filter((_, i) => i !== index),
    });
  }

  function moveComponent(from: number, to: number): void {
    if (to < 0 || to >= spec.components.length || from === to) return;
    const next = [...spec.components];
    const [item] = next.splice(from, 1);
    if (item === undefined) return;
    next.splice(to, 0, item);
    onChange({ ...spec, components: next });
  }

  function handleComponentKeydown(index: number, event: KeyboardEvent): void {
    if (!event.altKey || disabled) return;
    if (event.key === 'ArrowUp') {
      event.preventDefault();
      moveComponent(index, index - 1);
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      moveComponent(index, index + 1);
    }
  }

  function addTransform(compIndex: number): void {
    const comp = spec.components[compIndex];
    if (!comp) return;
    const stepType = newTransformTypes[compIndex] ?? 'lowercase';
    const transforms = [...(comp.transforms ?? []), defaultTransformStep(stepType)];
    updateComponent(compIndex, { transforms });
  }

  function updateTransform(compIndex: number, tIndex: number, nextStep: TransformStep): void {
    const comp = spec.components[compIndex];
    if (!comp) return;
    const transforms = (comp.transforms ?? []).map((s, i) => (i === tIndex ? nextStep : s));
    updateComponent(compIndex, { transforms });
  }

  function removeTransform(compIndex: number, tIndex: number): void {
    const comp = spec.components[compIndex];
    if (!comp) return;
    const transforms = (comp.transforms ?? []).filter((_, i) => i !== tIndex);
    updateComponent(compIndex, { transforms });
  }

  function moveTransform(compIndex: number, from: number, to: number): void {
    const comp = spec.components[compIndex];
    if (!comp) return;
    const list = [...(comp.transforms ?? [])];
    if (to < 0 || to >= list.length || from === to) return;
    const [item] = list.splice(from, 1);
    if (item === undefined) return;
    list.splice(to, 0, item);
    updateComponent(compIndex, { transforms: list });
  }

  function updateComponentLabel(index: number, value: string): void {
    const next = spec.components.map((c, i) => {
      if (i !== index) return c;
      if (value) return { ...c, label: value };
      const copy: SigningComponent = { source: c.source };
      if (c.transforms !== undefined) copy.transforms = c.transforms;
      return copy;
    });
    onChange({ ...spec, components: next });
  }

  function addPlacement(): void {
    onChange({
      ...spec,
      placements: [...spec.placements, defaultPlacement('header')],
    });
  }

  function updatePlacement(index: number, nextPlacement: SignaturePlacement): void {
    onChange({
      ...spec,
      placements: spec.placements.map((p, i) => (i === index ? nextPlacement : p)),
    });
  }

  function removePlacement(index: number): void {
    onChange({
      ...spec,
      placements: spec.placements.filter((_, i) => i !== index),
    });
  }

  function setNonceFormatType(nextType: NonceFormat['type']): void {
    const format: NonceFormat =
      nextType === 'alphaNumeric'
        ? { type: 'alphaNumeric', length: 16 }
        : nextType === 'hex'
          ? { type: 'hex', byte_len: 16 }
          : { type: 'uuidV4' };
    onChange({ ...spec, nonce: { format } });
  }

  function updateSourceField(index: number, source: ComponentSource): void {
    updateComponent(index, { source });
  }
</script>

<div class="sig-editor" data-testid="sig-profile-editor">
  <datalist id={varDatalistId}>
    {#each variableSuggestions as token (token)}
      <option value={token}></option>
    {/each}
  </datalist>

  <!-- Algorithm & Key -->
  <fieldset class="sig-section">
    <legend>{t('signature.algorithmSection')}</legend>

    <div class="sig-grid-3">
      <label class="sig-field">
        <span class="sig-label">{t('signature.algorithmLabel')}</span>
        <select
          class="sig-input"
          aria-label={t('signature.algorithmLabel')}
          data-testid="sig-algorithm-select"
          value={spec.algorithm.type}
          {disabled}
          onchange={(e) =>
            setAlgorithmType((e.currentTarget as HTMLSelectElement).value as SignatureAlgorithmType)}
        >
          <option value="hmac">{t('signature.algorithmHmac')}</option>
          <option value="rsaPkcs1v15">{t('signature.algorithmRsa')}</option>
          <option value="custom">{t('signature.algorithmCustom')}</option>
        </select>
      </label>

      {#if spec.algorithm.type === 'hmac'}
        <label class="sig-field">
          <span class="sig-label">{t('signature.hashLabel')}</span>
          <select
            class="sig-input"
            aria-label={t('signature.hashLabel')}
            data-testid="sig-hash-select"
            value={spec.algorithm.hash}
            {disabled}
            onchange={(e) => {
              if (spec.algorithm.type !== 'hmac') return;
              onChange({
                ...spec,
                algorithm: {
                  ...spec.algorithm,
                  hash: (e.currentTarget as HTMLSelectElement).value as HashAlgo,
                },
              });
            }}
          >
            {#each HASH_ALGOS as h (h)}
              <option value={h}>{h.toUpperCase()}</option>
            {/each}
          </select>
        </label>

        <label class="sig-field">
          <span class="sig-label">{t('signature.keyEncodingLabel')}</span>
          <select
            class="sig-input"
            aria-label={t('signature.keyEncodingLabel')}
            data-testid="sig-key-encoding-select"
            value={spec.algorithm.key_encoding ?? 'plainText'}
            {disabled}
            onchange={(e) => {
              if (spec.algorithm.type !== 'hmac') return;
              onChange({
                ...spec,
                algorithm: {
                  ...spec.algorithm,
                  key_encoding: (e.currentTarget as HTMLSelectElement).value as HmacKeyEncoding,
                },
              });
            }}
          >
            <option value="plainText">{t('signature.keyEncodingPlain')}</option>
            <option value="base64Decoded">{t('signature.keyEncodingBase64')}</option>
          </select>
        </label>
      {:else if spec.algorithm.type === 'rsaPkcs1v15'}
        <label class="sig-field">
          <span class="sig-label">{t('signature.hashLabel')}</span>
          <select
            class="sig-input"
            aria-label={t('signature.hashLabel')}
            data-testid="sig-hash-select"
            value={spec.algorithm.hash}
            {disabled}
            onchange={(e) => {
              if (spec.algorithm.type !== 'rsaPkcs1v15') return;
              onChange({
                ...spec,
                algorithm: {
                  ...spec.algorithm,
                  hash: (e.currentTarget as HTMLSelectElement).value as RsaHashAlgo,
                },
              });
            }}
          >
            {#each RSA_HASH_ALGOS as h (h)}
              <option value={h}>{h.toUpperCase()}</option>
            {/each}
          </select>
        </label>
      {:else}
        <label class="sig-field">
          <span class="sig-label">{t('signature.hashLabel')}</span>
          <select
            class="sig-input"
            aria-label={t('signature.hashLabel')}
            data-testid="sig-hash-select"
            value={spec.algorithm.hash ?? ''}
            {disabled}
            onchange={(e) => {
              if (spec.algorithm.type !== 'custom') return;
              const raw = (e.currentTarget as HTMLSelectElement).value;
              onChange({
                ...spec,
                algorithm: {
                  ...spec.algorithm,
                  hash: raw ? (raw as HashAlgo) : null,
                },
              });
            }}
          >
            <option value="">{t('signature.hashNone')}</option>
            {#each HASH_ALGOS as h (h)}
              <option value={h}>{h.toUpperCase()}</option>
            {/each}
          </select>
        </label>

        <label class="sig-field">
          <span class="sig-label">{t('signature.keyEncodingLabel')}</span>
          <select
            class="sig-input"
            aria-label={t('signature.keyEncodingLabel')}
            data-testid="sig-key-encoding-select"
            value={spec.algorithm.key_encoding ?? 'plainText'}
            {disabled}
            onchange={(e) => {
              if (spec.algorithm.type !== 'custom') return;
              onChange({
                ...spec,
                algorithm: {
                  ...spec.algorithm,
                  key_encoding: (e.currentTarget as HTMLSelectElement).value as HmacKeyEncoding,
                },
              });
            }}
          >
            <option value="plainText">{t('signature.keyEncodingPlain')}</option>
            <option value="base64Decoded">{t('signature.keyEncodingBase64')}</option>
          </select>
        </label>
      {/if}
    </div>

    <SignatureKeyInput
      mode={spec.algorithm.type === 'rsaPkcs1v15' ? 'rsa' : 'hmac'}
      secretRef={spec.algorithm.type === 'rsaPkcs1v15'
        ? spec.algorithm.private_key_ref
        : (spec.algorithm.secret_ref ?? { name: '' })}
      {secretNames}
      fingerprint={rsaFingerprint}
      {disabled}
      onChange={updateSecretRef}
      {onOpenPemImport}
    />
  </fieldset>

  <!-- Ordered Signing Components -->
  <fieldset class="sig-section">
    <legend>{t('signature.componentsSection')}</legend>
    <p class="sig-hint">{t('signature.dynamicVarHint')}</p>

    <div class="sig-comp-list" data-testid="sig-components-list">
      {#each spec.components as comp, idx (idx)}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          class="sig-comp-card"
          role="group"
          aria-label={t('signature.componentLabel', { index: idx + 1 })}
          data-testid={`sig-comp-row-${idx}`}
          draggable={!disabled}
          ondragstart={() => (dragIndex = idx)}
          ondragover={(e) => e.preventDefault()}
          ondrop={(e) => {
            e.preventDefault();
            if (dragIndex !== null && dragIndex !== idx) {
              moveComponent(dragIndex, idx);
            }
            dragIndex = null;
          }}
          onkeydown={(e) => handleComponentKeydown(idx, e)}
        >
          <div class="sig-comp-head">
            <span class="sig-index mono">#{idx + 1}</span>
            <input
              type="text"
              class="sig-input sig-comp-label-input"
              value={comp.label ?? ''}
              placeholder="label"
              aria-label={t('signature.componentLabel', { index: idx + 1 })}
              data-testid={`sig-comp-label-${idx}`}
              {disabled}
              oninput={(e) =>
                updateComponentLabel(idx, (e.currentTarget as HTMLInputElement).value)}
            />

            <select
              class="sig-input"
              aria-label={t('signature.componentSource', { index: idx + 1 })}
              data-testid={`sig-comp-source-${idx}`}
              value={comp.source.type}
              {disabled}
              onchange={(e) =>
                updateComponent(idx, {
                  source: defaultComponentSource(
                    (e.currentTarget as HTMLSelectElement).value as ComponentSourceType,
                  ),
                })}
            >
              {#each COMPONENT_SOURCE_TYPES as srcType (srcType)}
                <option value={srcType}>{srcType}</option>
              {/each}
            </select>

            {#if comp.source.type === 'header'}
              <input
                type="text"
                class="sig-input mono"
                value={comp.source.name}
                placeholder="X-Timestamp"
                aria-label={t('signature.componentHeaderName', { index: idx + 1 })}
                {disabled}
                oninput={(e) => {
                  if (comp.source.type !== 'header') return;
                  updateSourceField(idx, {
                    ...comp.source,
                    name: (e.currentTarget as HTMLInputElement).value,
                  });
                }}
              />
              <label class="sig-inline-check">
                <input
                  type="checkbox"
                  checked={comp.source.case_insensitive ?? true}
                  aria-label={t('signature.componentHeaderCaseInsensitive', { index: idx + 1 })}
                  {disabled}
                  onchange={(e) => {
                    if (comp.source.type !== 'header') return;
                    updateSourceField(idx, {
                      ...comp.source,
                      case_insensitive: (e.currentTarget as HTMLInputElement).checked,
                    });
                  }}
                />
                <span>CI</span>
              </label>
            {:else if comp.source.type === 'literal'}
              <input
                type="text"
                class="sig-input mono"
                list={varDatalistId}
                value={comp.source.value}
                placeholder={'{{client_id}}'}
                aria-label={t('signature.componentLiteralValue', { index: idx + 1 })}
                {disabled}
                oninput={(e) =>
                  updateSourceField(idx, {
                    type: 'literal',
                    value: (e.currentTarget as HTMLInputElement).value,
                  })}
              />
            {:else if comp.source.type === 'variable'}
              <input
                type="text"
                class="sig-input mono"
                list={varDatalistId}
                value={comp.source.name}
                placeholder="client_id"
                aria-label={t('signature.componentVariableName', { index: idx + 1 })}
                {disabled}
                oninput={(e) =>
                  updateSourceField(idx, {
                    type: 'variable',
                    name: (e.currentTarget as HTMLInputElement).value,
                  })}
              />
            {:else if comp.source.type === 'extractedField'}
              <input
                type="text"
                class="sig-input mono"
                value={comp.source.name}
                placeholder="access_token"
                aria-label={t('signature.componentExtractedName', { index: idx + 1 })}
                {disabled}
                oninput={(e) =>
                  updateSourceField(idx, {
                    type: 'extractedField',
                    name: (e.currentTarget as HTMLInputElement).value,
                  })}
              />
            {/if}

            <div class="sig-row-actions">
              <button
                type="button"
                class="sig-btn"
                aria-label={t('signature.moveComponentUp', { index: idx + 1 })}
                data-testid={`sig-comp-up-${idx}`}
                disabled={disabled || idx === 0}
                onclick={() => moveComponent(idx, idx - 1)}
              >
                ↑
              </button>
              <button
                type="button"
                class="sig-btn"
                aria-label={t('signature.moveComponentDown', { index: idx + 1 })}
                data-testid={`sig-comp-down-${idx}`}
                disabled={disabled || idx === spec.components.length - 1}
                onclick={() => moveComponent(idx, idx + 1)}
              >
                ↓
              </button>
              <button
                type="button"
                class="sig-btn sig-btn-danger"
                aria-label={t('signature.removeComponent', { index: idx + 1 })}
                data-testid={`sig-comp-remove-${idx}`}
                {disabled}
                onclick={() => removeComponent(idx)}
              >
                ×
              </button>
            </div>
          </div>

          <!-- Per-component transform pipeline -->
          <div class="sig-transforms">
            <span class="sig-label">{t('signature.transformsLabel')}:</span>
            {#each comp.transforms ?? [] as step, tIdx (tIdx)}
              <div class="sig-transform-chip" data-testid={`sig-transform-${idx}-${tIdx}`}>
                <span class="mono">{step.type}</span>
                {#if step.type === 'hash'}
                  <select
                    class="sig-input sig-input-sm"
                    aria-label={t('signature.transformHashAlgo', { tIndex: tIdx + 1 })}
                    value={step.algo}
                    {disabled}
                    onchange={(e) =>
                      updateTransform(idx, tIdx, {
                        type: 'hash',
                        algo: (e.currentTarget as HTMLSelectElement).value as HashAlgo,
                      })}
                  >
                    {#each HASH_ALGOS as h (h)}
                      <option value={h}>{h}</option>
                    {/each}
                  </select>
                {:else if step.type === 'hexEncode'}
                  <label class="sig-inline-check">
                    <input
                      type="checkbox"
                      checked={step.uppercase ?? false}
                      aria-label={t('signature.transformHexUpper', { tIndex: tIdx + 1 })}
                      {disabled}
                      onchange={(e) =>
                        updateTransform(idx, tIdx, {
                          type: 'hexEncode',
                          uppercase: (e.currentTarget as HTMLInputElement).checked,
                        })}
                    />
                    <span>UPPER</span>
                  </label>
                {:else if step.type === 'urlEncode'}
                  <select
                    class="sig-input sig-input-sm"
                    aria-label={t('signature.transformUrlMode', { tIndex: tIdx + 1 })}
                    value={step.mode ?? 'rfc3986'}
                    {disabled}
                    onchange={(e) =>
                      updateTransform(idx, tIdx, {
                        type: 'urlEncode',
                        mode: (e.currentTarget as HTMLSelectElement).value as UrlEncodeMode,
                      })}
                  >
                    <option value="rfc3986">rfc3986</option>
                    <option value="formPlus">formPlus</option>
                  </select>
                {:else if step.type === 'formatTimestamp'}
                  <select
                    class="sig-input sig-input-sm"
                    aria-label={t('signature.transformTsFormat', { tIndex: tIdx + 1 })}
                    value={step.format}
                    {disabled}
                    onchange={(e) =>
                      updateTransform(idx, tIdx, {
                        ...step,
                        format: (e.currentTarget as HTMLSelectElement).value as TimestampFormat,
                      })}
                  >
                    <option value="unixSeconds">unixSeconds</option>
                    <option value="unixMillis">unixMillis</option>
                    <option value="iso8601Utc">iso8601Utc</option>
                    <option value="iso8601Offset">iso8601Offset</option>
                  </select>
                  <input
                    type="number"
                    class="sig-input sig-input-sm"
                    value={step.tz_offset_minutes ?? 0}
                    aria-label={t('signature.transformTsOffset', { tIndex: tIdx + 1 })}
                    {disabled}
                    oninput={(e) =>
                      updateTransform(idx, tIdx, {
                        ...step,
                        tz_offset_minutes: Number((e.currentTarget as HTMLInputElement).value) || 0,
                      })}
                  />
                {:else if step.type === 'join'}
                  <input
                    type="text"
                    class="sig-input sig-input-sm mono"
                    value={step.separator}
                    aria-label={t('signature.transformJoinSep', { tIndex: tIdx + 1 })}
                    {disabled}
                    oninput={(e) =>
                      updateTransform(idx, tIdx, {
                        type: 'join',
                        separator: (e.currentTarget as HTMLInputElement).value,
                      })}
                  />
                {/if}
                <button
                  type="button"
                  class="sig-btn sig-btn-xs"
                  aria-label={t('signature.moveTransformUp', { tIndex: tIdx + 1 })}
                  disabled={disabled || tIdx === 0}
                  onclick={() => moveTransform(idx, tIdx, tIdx - 1)}
                >
                  ←
                </button>
                <button
                  type="button"
                  class="sig-btn sig-btn-xs"
                  aria-label={t('signature.moveTransformDown', { tIndex: tIdx + 1 })}
                  disabled={disabled || tIdx === (comp.transforms?.length ?? 0) - 1}
                  onclick={() => moveTransform(idx, tIdx, tIdx + 1)}
                >
                  →
                </button>
                <button
                  type="button"
                  class="sig-btn sig-btn-xs sig-btn-danger"
                  aria-label={t('signature.removeTransform', { tIndex: tIdx + 1 })}
                  {disabled}
                  onclick={() => removeTransform(idx, tIdx)}
                >
                  ×
                </button>
              </div>
            {/each}

            <div class="sig-add-transform">
              <select
                class="sig-input sig-input-sm"
                aria-label={t('signature.addTransformSelect', { index: idx + 1 })}
                value={newTransformTypes[idx] ?? 'lowercase'}
                {disabled}
                onchange={(e) => {
                  newTransformTypes = {
                    ...newTransformTypes,
                    [idx]: (e.currentTarget as HTMLSelectElement).value as TransformStepType,
                  };
                }}
              >
                {#each TRANSFORM_STEP_TYPES as stepType (stepType)}
                  <option value={stepType}>{stepType}</option>
                {/each}
              </select>
              <button
                type="button"
                class="sig-btn sig-btn-xs"
                data-testid={`sig-add-transform-${idx}`}
                {disabled}
                onclick={() => addTransform(idx)}
              >
                + {t('signature.addTransform')}
              </button>
            </div>
          </div>
        </div>
      {/each}
    </div>

    <button
      type="button"
      class="sig-btn"
      data-testid="sig-add-component"
      {disabled}
      onclick={addComponent}
    >
      + {t('signature.addComponent')}
    </button>
  </fieldset>

  <!-- Canonicalization, Encoding, Timestamp & Nonce -->
  <fieldset class="sig-section">
    <legend>{t('signature.canonicalSection')}</legend>

    <div class="sig-grid-3">
      <label class="sig-field">
        <span class="sig-label">{t('signature.separatorLabel')}</span>
        <input
          type="text"
          class="sig-input mono"
          value={encodeSeparatorDisplay(spec.separator)}
          placeholder="\n"
          aria-label={t('signature.separatorLabel')}
          data-testid="sig-separator-input"
          {disabled}
          oninput={(e) =>
            onChange({
              ...spec,
              separator: decodeSeparatorInput((e.currentTarget as HTMLInputElement).value),
            })}
        />
      </label>

      <label class="sig-field">
        <span class="sig-label">{t('signature.trailingNewlineLabel')}</span>
        <select
          class="sig-input"
          aria-label={t('signature.trailingNewlineLabel')}
          data-testid="sig-trailing-newline-select"
          value={spec.trailingNewline}
          {disabled}
          onchange={(e) =>
            onChange({
              ...spec,
              trailingNewline: (e.currentTarget as HTMLSelectElement).value as TrailingNewline,
            })}
        >
          <option value="none">None</option>
          <option value="lf">LF (\n)</option>
          <option value="crLf">CRLF (\r\n)</option>
        </select>
      </label>

      <label class="sig-field">
        <span class="sig-label">{t('signature.outputEncodingLabel')}</span>
        <select
          class="sig-input"
          aria-label={t('signature.outputEncodingLabel')}
          data-testid="sig-encoding-select"
          value={spec.outputEncoding}
          {disabled}
          onchange={(e) =>
            onChange({
              ...spec,
              outputEncoding: (e.currentTarget as HTMLSelectElement).value as SignatureEncoding,
            })}
        >
          <option value="hexLower">hexLower</option>
          <option value="hexUpper">hexUpper</option>
          <option value="base64">base64</option>
          <option value="base64Url">base64Url</option>
        </select>
      </label>
    </div>

    <div class="sig-grid-3">
      <label class="sig-field">
        <span class="sig-label">{t('signature.timestampFormatLabel')}</span>
        <select
          class="sig-input"
          aria-label={t('signature.timestampFormatLabel')}
          data-testid="sig-timestamp-format"
          value={spec.timestamp.format}
          {disabled}
          onchange={(e) =>
            onChange({
              ...spec,
              timestamp: {
                ...spec.timestamp,
                format: (e.currentTarget as HTMLSelectElement).value as TimestampFormat,
              },
            })}
        >
          <option value="unixSeconds">unixSeconds</option>
          <option value="unixMillis">unixMillis</option>
          <option value="iso8601Utc">iso8601Utc</option>
          <option value="iso8601Offset">iso8601Offset</option>
        </select>
      </label>

      {#if spec.timestamp.format === 'iso8601Offset'}
        <label class="sig-field">
          <span class="sig-label">{t('signature.timestampOffsetLabel')}</span>
          <input
            type="number"
            class="sig-input"
            value={spec.timestamp.tzOffsetMinutes}
            aria-label={t('signature.timestampOffsetLabel')}
            data-testid="sig-timestamp-offset"
            {disabled}
            oninput={(e) =>
              onChange({
                ...spec,
                timestamp: {
                  ...spec.timestamp,
                  tzOffsetMinutes: Number((e.currentTarget as HTMLInputElement).value) || 0,
                },
              })}
          />
        </label>
      {/if}

      <label class="sig-field">
        <span class="sig-label">{t('signature.nonceFormatLabel')}</span>
        <select
          class="sig-input"
          aria-label={t('signature.nonceFormatLabel')}
          data-testid="sig-nonce-format"
          value={spec.nonce.format.type}
          {disabled}
          onchange={(e) =>
            setNonceFormatType((e.currentTarget as HTMLSelectElement).value as NonceFormat['type'])}
        >
          <option value="uuidV4">uuidV4</option>
          <option value="alphaNumeric">alphaNumeric</option>
          <option value="hex">hex</option>
        </select>
      </label>

      {#if spec.nonce.format.type === 'alphaNumeric'}
        <label class="sig-field">
          <span class="sig-label">{t('signature.nonceLengthLabel')}</span>
          <input
            type="number"
            min="1"
            max="128"
            class="sig-input"
            value={spec.nonce.format.length}
            aria-label={t('signature.nonceLengthLabel')}
            {disabled}
            oninput={(e) =>
              onChange({
                ...spec,
                nonce: {
                  format: {
                    type: 'alphaNumeric',
                    length: Math.max(1, Number((e.currentTarget as HTMLInputElement).value) || 16),
                  },
                },
              })}
          />
        </label>
      {:else if spec.nonce.format.type === 'hex'}
        <label class="sig-field">
          <span class="sig-label">{t('signature.nonceLengthLabel')}</span>
          <input
            type="number"
            min="1"
            max="128"
            class="sig-input"
            value={spec.nonce.format.byte_len}
            aria-label={t('signature.nonceLengthLabel')}
            {disabled}
            oninput={(e) =>
              onChange({
                ...spec,
                nonce: {
                  format: {
                    type: 'hex',
                    byte_len: Math.max(1, Number((e.currentTarget as HTMLInputElement).value) || 16),
                  },
                },
              })}
          />
        </label>
      {/if}
    </div>
  </fieldset>

  <!-- Multi-Placement List -->
  <fieldset class="sig-section">
    <legend>{t('signature.placementsSection')}</legend>

    <div class="sig-placement-list" data-testid="sig-placements-list">
      {#each spec.placements as placement, pIdx (pIdx)}
        <div class="sig-placement-row" data-testid={`sig-placement-row-${pIdx}`}>
          <select
            class="sig-input"
            aria-label={t('signature.placementType', { index: pIdx + 1 })}
            value={placement.type}
            {disabled}
            onchange={(e) =>
              updatePlacement(
                pIdx,
                defaultPlacement((e.currentTarget as HTMLSelectElement).value as SignaturePlacementType),
              )}
          >
            <option value="header">Header</option>
            <option value="queryParam">Query Param</option>
            <option value="bodyJsonField">Body JSON Field</option>
          </select>

          {#if placement.type === 'header'}
            <input
              type="text"
              class="sig-input mono"
              value={placement.name}
              placeholder="X-Signature"
              aria-label={t('signature.placementHeaderName', { index: pIdx + 1 })}
              {disabled}
              oninput={(e) =>
                updatePlacement(pIdx, {
                  type: 'header',
                  name: (e.currentTarget as HTMLInputElement).value,
                })}
            />
          {:else if placement.type === 'queryParam'}
            <input
              type="text"
              class="sig-input mono"
              value={placement.name}
              placeholder="signature"
              aria-label={t('signature.placementQueryName', { index: pIdx + 1 })}
              {disabled}
              oninput={(e) =>
                updatePlacement(pIdx, {
                  type: 'queryParam',
                  name: (e.currentTarget as HTMLInputElement).value,
                })}
            />
          {:else}
            <input
              type="text"
              class="sig-input mono"
              value={formatBodyJsonPath(placement.path)}
              placeholder="meta.signature"
              aria-label={t('signature.placementBodyPath', { index: pIdx + 1 })}
              {disabled}
              oninput={(e) =>
                updatePlacement(pIdx, {
                  type: 'bodyJsonField',
                  path: parseBodyJsonPath((e.currentTarget as HTMLInputElement).value),
                })}
            />
          {/if}

          <button
            type="button"
            class="sig-btn sig-btn-danger"
            aria-label={t('signature.removePlacement', { index: pIdx + 1 })}
            {disabled}
            onclick={() => removePlacement(pIdx)}
          >
            ×
          </button>
        </div>
      {/each}
    </div>

    <button
      type="button"
      class="sig-btn"
      data-testid="sig-add-placement"
      {disabled}
      onclick={addPlacement}
    >
      + {t('signature.addPlacement')}
    </button>
  </fieldset>
</div>

<style>
  .sig-editor {
    display: grid;
    gap: var(--space-3);
  }
  .sig-section {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: var(--space-3);
    margin: 0;
    display: grid;
    gap: var(--space-2);
  }
  .sig-section legend {
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold, 600);
    padding: 0 var(--space-1);
  }
  .sig-grid-3 {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: var(--space-2);
  }
  .sig-field {
    display: grid;
    gap: var(--space-1);
  }
  .sig-label,
  .sig-hint {
    font-size: var(--text-xs);
    color: var(--muted);
    margin: 0;
  }
  .sig-input {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--fg);
    font-size: var(--text-xs);
  }
  .sig-input-sm {
    padding: 2px var(--space-1);
    max-width: 120px;
  }
  .sig-comp-list,
  .sig-placement-list {
    display: grid;
    gap: var(--space-2);
  }
  .sig-comp-card {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
    background: var(--bg);
    display: grid;
    gap: var(--space-2);
  }
  .sig-comp-head {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }
  .sig-index {
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-comp-label-input {
    width: 110px;
  }
  .sig-row-actions {
    margin-left: auto;
    display: flex;
    gap: var(--space-1);
  }
  .sig-transforms {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    align-items: center;
  }
  .sig-transform-chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 2px var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill, 999px);
    background: var(--panel);
    font-size: var(--text-xs);
  }
  .sig-add-transform {
    display: inline-flex;
    gap: var(--space-1);
    align-items: center;
  }
  .sig-inline-check {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .sig-placement-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }
  .sig-btn {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--btn-border, var(--border));
    border-radius: var(--radius-sm);
    background: var(--btn-bg, var(--panel));
    color: var(--btn-fg, var(--fg));
    font-size: var(--text-xs);
    cursor: pointer;
    justify-self: start;
  }
  .sig-btn-xs {
    padding: 1px 6px;
  }
  .sig-btn-danger {
    color: var(--err);
  }
</style>
