import React from "react";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";
import type { UzbekAlphabet } from "@/bindings";

interface UzbekAlphabetProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const UzbekAlphabetSetting: React.FC<UzbekAlphabetProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();

    return (
      <SettingContainer
        title={t("settings.general.uzbekAlphabet.title")}
        description={t("settings.general.uzbekAlphabet.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <Dropdown
          // The letters lead, so the choice reads the same in every language.
          options={[
            {
              value: "official",
              label: `sh ch oʻ gʻ · ${t("settings.general.uzbekAlphabet.options.official")}`,
            },
            {
              value: "new",
              label: `ş ç ö ğ · ${t("settings.general.uzbekAlphabet.options.new")}`,
            },
          ]}
          selectedValue={getSetting("uzbek_alphabet") ?? "official"}
          onSelect={(value) =>
            updateSetting("uzbek_alphabet", value as UzbekAlphabet)
          }
          disabled={isUpdating("uzbek_alphabet")}
        />
      </SettingContainer>
    );
  },
);
