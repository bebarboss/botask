import { Link } from "@tanstack/react-router";
import { IconAlertTriangle, IconSparkles } from "@/components/icons";
import { Button } from "@/components/ui/button";
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item";
import { PROVIDERS_ADDRESS } from "@/lib/ai-connection/paths";
import { IS_BOTASK } from "@/lib/botask";

/**
 * Home when no AI model is connected yet (HomeNoModel.dc.html).
 * Browse Settings / setup; the composer stays disabled until a model is ready.
 */
export function HomeNoModelCard() {
  return (
    <Item className="w-full max-w-2xl rounded-xl" size="default" variant="outline">
      <ItemMedia variant="icon">
        <IconAlertTriangle className="text-warning" />
      </ItemMedia>
      <ItemContent>
        <ItemTitle className="text-base">Connect an AI model to start</ItemTitle>
        <ItemDescription className="line-clamp-none">
          Your Bots need a model to think with. Until then you can look around,
          set up connections, rules and folders.
        </ItemDescription>
        <div className="mt-3 flex flex-wrap gap-2">
          <Button render={<Link to={PROVIDERS_ADDRESS} />} size="sm">
            <IconSparkles />
            {IS_BOTASK ? "Connect Claude or another AI" : "Use Ollama on this computer"}
          </Button>
          <Button
            render={<Link to={PROVIDERS_ADDRESS} />}
            size="sm"
            variant="outline"
          >
            {IS_BOTASK ? "Connect with an API key" : "Add a cloud API key"}
          </Button>
          <Button
            render={<Link to="/onboarding" />}
            size="sm"
            variant="outline"
          >
            Run setup again
          </Button>
        </div>
      </ItemContent>
    </Item>
  );
}
